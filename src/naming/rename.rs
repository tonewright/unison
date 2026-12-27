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
        let mut counts = HashMap::with_capacity(n);
        for row in &rows {
            if row.proposed != row.original
                && let Some(name) = &row.proposed
            {
                *counts.entry(name.as_str()).or_insert(0usize) += 1;
            }
        }
        let mut next = vec![None; n];
        let mut done = vec![true; n];
        let mut conflicts = vec![];
        for (i, row) in rows.iter().enumerate() {
            let Some(name) = &row.proposed else { continue };
            if row.proposed == row.original {
                continue;
            }
            if counts[name.as_str()] > 1 {
                conflicts.push((i, RenameIssue::Duplicate));
                continue;
            }
            match owners.get(name.as_str()) {
                Some(None) => {
                    conflicts.push((i, RenameIssue::Occupied));
                    continue;
                }
                Some(&owner) => next[i] = owner,
                None => (),
            }
            done[i] = false;
        }
        for (i, issue) in conflicts {
            rows[i].issue = Some(issue);
        }
        // Every remaining change has at most one owner and one claimant.
        // Walk dependencies iteratively, emitting the vacating row first.
        let mut order = vec![];
        let mut path: Vec<usize> = vec![];
        let mut visiting = vec![false; n];
        for start in 0..n {
            if done[start] {
                continue;
            }
            let mut cursor = Some(start);
            let mut blocked = false;
            while let Some(i) = cursor {
                if done[i] {
                    blocked = rows[i].issue.is_some() || rows[i].original == rows[i].proposed;
                    break;
                }
                if visiting[i] {
                    while let Some(j) = path.pop() {
                        rows[j].issue = Some(RenameIssue::Cycle);
                        done[j] = true;
                        if j == i {
                            break;
                        }
                    }
                    blocked = true;
                    break;
                }
                visiting[i] = true;
                path.push(i);
                cursor = next[i];
            }
            while let Some(i) = path.pop() {
                done[i] = true;
                if blocked {
                    rows[i].issue = Some(RenameIssue::Occupied)
                } else {
                    order.push(i)
                }
            }
        }
        Self { rows, order }
    }
}
