//! Weighted strand candidates in a prepared rest skeleton.
//!
//! The caller supplies one row per joint. Keep the same region identifiers
//! across rigs and mark manually paired, excluded or ambiguous rows as body
//! anchors or protected. No geometry, weight transfer or simulation is required.

use crate::Skeleton;
mod compare;
pub use compare::{Comparison, Joint, Mapping, Mode, PathChoice, Proposal, Review, Shape};
use std::fmt;

/// A declared or inferred strand type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "toml",
    derive(serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Kind {
    /// Hair, matched by angle.
    Hair,
    /// Skirt, matched by angle.
    Skirt,
    /// Cloth, compared per joint by proximity during intake.
    Cloth,
}

/// Meaning supplied by the adapter, independent of the joint's display name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A body attachment with a caller-defined region ID shared across rigs.
    Body(usize),
    /// A boundary that must not participate in automatic chain matching.
    Protected,
    /// An unclassified joint, even if it has a local name.
    Unknown,
    /// A known strand joint.
    Strand(Kind),
}

/// Weight summaries for one bone. Sum over the same vertices in both fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evidence {
    /// Adapter's classification.
    pub role: Role,
    /// Sum of weights on this joint.
    pub mass: f64,
    /// Sum of per-vertex lesser weights on this joint and its nearest body
    /// ancestor. Use zero for body and protected rows or without an anchor.
    pub shared: f64,
}

/// Caller-selected cutoffs. Masses are sums of unit weights, not percentages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// A group needs strictly more total mass than this to qualify.
    pub min_mass: f64,
    /// Split an unknown branching root with at most this much mass.
    pub fork_mass: f64,
    /// Largest permitted shared / total mass, inclusive, in `[0, 1]`.
    pub max_shared: f64,
}

/// A candidate's structural and weight assessment, before any shape test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Eligible for comparison. An unknown group still needs shape evidence.
    Free,
    /// Too much weight is shared with the supporting joint.
    BodyHelper,
    /// A body or protected joint lies below this candidate.
    Blocked,
    /// A known strand below an unknown joint prevents reading the whole subtree.
    Mixed,
    /// A low-mass branching root was skipped to consider children separately.
    Fork,
    /// Too little mass to infer independence.
    Unweighted,
    /// No supporting body ancestor.
    Unanchored,
}

/// One disjoint group, including rejected candidates for review.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// Source row of the first joint in the group.
    pub root: usize,
    /// Nearest supporting body joint in this rig.
    pub anchor: Option<usize>,
    /// Region of the supporting joint, if any.
    pub region: Option<usize>,
    /// Known kind, or none if the host left it unknown.
    pub kind: Option<Kind>,
    /// Original joint indices, parents before children, root first.
    pub members: Vec<usize>,
    /// Sum of member masses.
    pub mass: f64,
    /// Ratio of summed shared mass to total mass, absent for zero mass.
    pub shared_fraction: Option<f64>,
    /// Why the group was accepted or rejected.
    pub status: Status,
}

/// Invalid input to chain analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainError {
    /// Evidence count differs from the joint count.
    Length,
    /// Negative or nonfinite cutoff, or a fraction outside [0, 1].
    Limits,
    /// Invalid mass or shared mass at this row.
    Evidence(usize),
    /// Nonfinite total at this group's root.
    Overflow(usize),
    /// Source root of a repeated, invalid or ineligible path selection.
    Path(usize),
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length => f.write_str("expected one evidence row per joint"),
            Self::Limits => f.write_str("invalid chain thresholds"),
            Self::Evidence(i) => write!(f, "inconsistent weight evidence at joint {i}"),
            Self::Overflow(i) => write!(f, "weight sum overflow at root {i}"),
            Self::Path(i) => write!(f, "invalid target path for source root {i}"),
        }
    }
}

impl std::error::Error for ChainError {}

/// Reusable analysis borrowing one validated skeleton.
#[derive(Debug)]
pub struct Chains<'a> {
    pub(crate) rig: &'a Skeleton,
    pub(crate) groups: Vec<Chain>,
    // Position of each non-body row in its own group. Parent lookups stay
    // constant-time even if members of several forks are interleaved.
    slot: Vec<usize>,
}

impl<'a> Chains<'a> {
    /// Analyze the forest in linear time. Reject invalid thresholds, lengths,
    /// nonfinite sums, or shared mass exceeding either participant's mass.
    pub fn analyze(
        rig: &'a Skeleton,
        rows: &[Evidence],
        limits: Limits,
    ) -> Result<Self, ChainError> {
        use Role::*;
        let n = rig.bones().len();
        if n != rows.len() {
            return Err(ChainError::Length);
        }
        if !valid_mass(limits.min_mass)
            || !valid_mass(limits.fork_mass)
            || !(0.0..=1.0).contains(&limits.max_shared)
        {
            return Err(ChainError::Limits);
        }

        let role = |i: usize| rig.role(i, rows[i].role);

        // Summarize descendants once. Walking the subtree afresh for every
        // candidate is quadratic on a long trunk with many protected tips.
        let mut children = vec![0usize; n];
        let mut blocked = vec![false; n];
        let mut mixed = vec![false; n];
        for &i in rig.parent_first.iter().rev() {
            if let Some(p) = rig.bones()[i].parent {
                children[p] += 1;
                let current = role(i);
                blocked[p] |= blocked[i] || matches!(current, Body(_) | Protected);
                mixed[p] |= mixed[i] || current != Unknown;
            }
        }

        let mut anchors = vec![None; n];
        let mut owner: Vec<Option<usize>> = vec![None; n];
        let mut slot = vec![0; n];
        let mut groups: Vec<Chain> = Vec::new();
        let mut shared = Vec::new();
        for &i in &rig.parent_first {
            let parent = rig.bones()[i].parent;
            let row = Evidence {
                role: role(i),
                ..rows[i]
            };
            let anchor = parent.and_then(|p| anchors[p]);
            if !valid_mass(row.mass)
                || !valid_mass(row.shared)
                || row.shared > row.mass
                || row.shared > anchor.map_or(0., |a: usize| rows[a].mass)
                || (matches!(row.role, Body(_) | Protected) && row.shared != 0.)
            {
                return Err(ChainError::Evidence(i));
            }
            anchors[i] = match row.role {
                Body(_) => Some(i),
                Protected => None,
                _ => anchor,
            };
            let kind = match row.role {
                Body(_) | Protected => continue,
                Strand(k) => Some(k),
                Unknown => None,
            };
            let inherited = parent
                .filter(|&p| role(p) == row.role)
                .and_then(|p| owner[p])
                .filter(|&g| kind.is_some() || groups[g].status == Status::Free);
            let group = inherited.unwrap_or_else(|| {
                let status = if blocked[i] {
                    Status::Blocked
                } else if kind.is_none() && mixed[i] {
                    Status::Mixed
                } else if kind.is_none() && children[i] > 1 && row.mass <= limits.fork_mass {
                    Status::Fork
                } else if anchor.is_none() {
                    Status::Unanchored
                } else {
                    Status::Free
                };
                let region = anchor.and_then(|a| match rows[a].role {
                    Body(region) => Some(region),
                    _ => None,
                });
                groups.push(Chain {
                    root: i,
                    anchor,
                    region,
                    kind,
                    members: Vec::new(),
                    mass: 0.,
                    shared_fraction: None,
                    status,
                });
                shared.push(0.);
                groups.len() - 1
            });
            owner[i] = Some(group);
            slot[i] = groups[group].members.len();
            groups[group].members.push(i);
            groups[group].mass += row.mass;
            shared[group] += row.shared;
        }
        for (group, shared) in groups.iter_mut().zip(shared) {
            if !group.mass.is_finite() || !shared.is_finite() {
                return Err(ChainError::Overflow(group.root));
            }
            if group.mass > 0. {
                group.shared_fraction = Some(shared / group.mass);
            }
            if group.status == Status::Free {
                if group.mass <= limits.min_mass {
                    group.status = Status::Unweighted;
                } else if group.shared_fraction.is_some_and(|s| s > limits.max_shared) {
                    group.status = Status::BodyHelper;
                }
            }
        }
        Ok(Self { rig, groups, slot })
    }

    /// Groups in traversal order. Use their original row indices for identity.
    pub fn groups(&self) -> &[Chain] {
        &self.groups
    }

    /// Validated rig underlying these groups.
    pub fn skeleton(&self) -> &Skeleton {
        self.rig
    }
}

fn valid_mass(v: f64) -> bool {
    v.is_finite() && v >= 0.
}
