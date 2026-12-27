use super::{CompiledProfile, FormatError, NameResolution, NameReview, NameRow, NamedSkeleton};
use crate::Skeleton;
use std::collections::HashMap;

/// Additional host reservations, in original row order. Out-of-range
/// entries have no effect. Comparisons use exact destination strings.
#[derive(Clone, Debug, Default)]
pub struct RenameOptions {
    /// Rows the host must leave untouched.
    pub protected: Vec<usize>,
}

/// Why a proposed change needs review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RenameIssue {
    /// Blank or missing source.
    Unnamed,
    /// No source identity.
    Unknown,
    /// Several possible identities.
    Ambiguous,
    /// Source reserved by profile or host.
    Protected,
    /// An incomplete or malformed form requires an author decision.
    UnsupportedForm,
    /// Destination cannot safely express this identity.
    Format(FormatError),
    /// Another proposal has the same spelling.
    Duplicate,
    /// Destination held by a stationary, blocked or nonunique owner.
    Occupied,
    /// A swap or longer cycle needs temporary names.
    Cycle,
}

/// Preview for one input row. A proposal can be present even when blocked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameRow {
    /// Original label, including blank text.
    pub original: Option<String>,
    /// Preferred spelling if available.
    pub proposed: Option<String>,
    /// First blocking issue.
    pub issue: Option<RenameIssue>,
}

/// Pure preview. Nothing writes to a skeleton, scene or file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenamePlan {
    /// One row per bone in source order.
    pub rows: Vec<RenameRow>,
    /// Indices of unblocked changes, ordered to vacate existing labels first.
    pub order: Vec<usize>,
}

impl CompiledProfile {
    /// Translate one analyzed row, preserving local numbers and role hints.
    /// Use [RenamePlan] to check collisions and dependencies across a rig.
    pub fn translate(&self, row: &NameRow) -> Result<String, RenameIssue> {
        let id = match &row.resolution {
            NameResolution::Protected if row.review == Some(NameReview::UnsupportedForm) => {
                return Err(RenameIssue::UnsupportedForm);
            }
            NameResolution::Protected => return Err(RenameIssue::Protected),
            NameResolution::Ambiguous(_) => return Err(RenameIssue::Ambiguous),
            NameResolution::Unknown => return Err(RenameIssue::Unknown),
            NameResolution::Unnamed => return Err(RenameIssue::Unnamed),
            NameResolution::Recognized(id) => id,
        };
        if let Some(hints) = self.hints.get(&id.role)
            && (hints.chain != row.chain
                || hints.twist.as_ref() != row.limb.as_ref().map(|b| &b.role))
        {
            return Err(RenameIssue::Format(FormatError::Conflict));
        }
        if let Some(address) = row.address() {
            self.format_local(&address)
        } else {
            self.format(id)
        }
        .map_err(RenameIssue::Format)
    }
}

impl RenamePlan {
    /// Analyze the source, then preview changes. See [Self::from_named].
    pub fn build(
        rig: &Skeleton,
        source: &CompiledProfile,
        target: &CompiledProfile,
        options: &RenameOptions,
    ) -> Self {
        Self::from_named(&source.analyze(rig), target, options)
    }
    /// Reuse existing analysis. Expected linear work in rows and label bytes
    /// after formatting, including transitive blockers and cycles.
    pub fn from_named(
        rig: &NamedSkeleton,
        target: &CompiledProfile,
        options: &RenameOptions,
    ) -> Self {
        let n = rig.bones().len();
        let mut protected = vec![false; n];
        for &i in &options.protected {
            if i < n {
                protected[i] = true
            }
        }
        let mut owners = HashMap::with_capacity(n);
        let mut rows = Vec::with_capacity(n);
        for (i, (b, name)) in rig.bones().iter().zip(rig.rows()).enumerate() {
            if let Some(label) = b.label() {
                owners
                    .entry(label)
                    .and_modify(|owner| *owner = None)
                    .or_insert(Some(i));
            }
            let result = if protected[i] {
                Err(RenameIssue::Protected)
            } else {
                target.translate(name)
            };
            let (proposed, issue) = match result {
                Ok(s) => (Some(s), None),
                Err(e) => (None, Some(e)),
            };
            rows.push(RenameRow {
                original: b.name.clone(),
                proposed,
                issue,
            });
        }
        let order = schedule(&mut rows, owners);
        Self { rows, order }
    }
}

#[derive(Clone, Copy)]
enum Change {
    Stay,
    Move(Option<usize>),
    Blocked(RenameIssue),
    Visiting,
    Vacated,
}

fn dependencies(rows: &[RenameRow], owners: HashMap<&str, Option<usize>>) -> Vec<Change> {
    let mut changes = vec![Change::Stay; rows.len()];
    let mut claims = HashMap::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let Some(name) = row.proposed.as_deref() else {
            continue;
        };
        if row.original.as_deref() == Some(name) {
            continue;
        }
        // Duplicate takes precedence over occupancy even on a third claim.
        changes[i] = if let Some(other) = claims.insert(name, i) {
            changes[other] = Change::Blocked(RenameIssue::Duplicate);
            Change::Blocked(RenameIssue::Duplicate)
        } else {
            match owners.get(name) {
                Some(None) => Change::Blocked(RenameIssue::Occupied),
                Some(&owner) => Change::Move(owner),
                None => Change::Move(None),
            }
        };
    }
    changes
}

fn schedule(rows: &mut [RenameRow], owners: HashMap<&str, Option<usize>>) -> Vec<usize> {
    let mut changes = dependencies(rows, owners);
    let mut order = Vec::new();
    let mut path = Vec::new();
    // With duplicate destinations removed, each move has at most one
    // predecessor and one successor. A cycle therefore spans the entire
    // current path. A path ending at a previously vacated row is safe.
    for start in 0..rows.len() {
        if !matches!(changes[start], Change::Move(_)) {
            continue;
        }
        let mut cursor = Some(start);
        let mut result = Change::Vacated;
        while let Some(i) = cursor {
            match changes[i] {
                Change::Move(next) => {
                    changes[i] = Change::Visiting;
                    path.push(i);
                    cursor = next;
                }
                Change::Vacated => break,
                Change::Visiting => {
                    result = Change::Blocked(RenameIssue::Cycle);
                    break;
                }
                Change::Stay | Change::Blocked(_) => {
                    result = Change::Blocked(RenameIssue::Occupied);
                    break;
                }
            }
        }
        while let Some(i) = path.pop() {
            changes[i] = result;
            if matches!(result, Change::Vacated) {
                order.push(i);
            }
        }
    }
    for (row, change) in rows.iter_mut().zip(changes) {
        if let Change::Blocked(issue) = change {
            row.issue = Some(issue);
        }
    }
    order
}
