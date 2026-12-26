// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Resolve prepared rest rigs in memory. Decision order adapted from Overtone
//! f1d095b11, overtone-borrow/src/paired.rs (taken and hers).

use crate::chains::{
    Chain, ChainError, Chains, Evidence, Limits, Mapping, Mode, PathChoice, Proposal, Review, Role,
    Status,
};
use crate::{Choice, Gap, MatchError, Matcher, Outcome, Reason, Skeleton, Twists, names};
use std::fmt;
mod hierarchy;
mod reach;
pub use hierarchy::{Prepared, Vote, centered};
pub use reach::{Assessment, Reach, ReachRules};

/// Caller-selected thresholds. Both rigs must be in aligned metre space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Inclusive head proximity and preferred twist namesake radius.
    pub radius: f64,
    /// Strict minimum downward slope for unknown strands.
    pub min_drop: f64,
    /// Weight evidence thresholds for both rigs.
    pub weights: Limits,
}

/// A failed input check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Invalid choices or radius.
    Matching(MatchError),
    /// Invalid weight summaries or thresholds.
    Chains(ChainError),
    /// Invalid proposed hierarchy or aligned coordinates.
    Skeleton(crate::SkeletonError),
    /// Equally plausible source representatives, holders or parents.
    TiedSources(Vec<usize>),
    /// Index of a malformed attachment vote.
    Vote(usize),
    /// Missing mass measurement between a member and its new anchor.
    MissingShared(usize, usize),
    /// A named bilateral pair needs a head on this row.
    MissingHead(usize),
}

impl From<crate::SkeletonError> for Error {
    fn from(e: crate::SkeletonError) -> Self {
        Self::Skeleton(e)
    }
}

impl From<MatchError> for Error {
    fn from(e: MatchError) -> Self {
        Self::Matching(e)
    }
}
impl From<ChainError> for Error {
    fn from(e: ChainError) -> Self {
        Self::Chains(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Matching(e) => e.fmt(f),
            Self::Chains(e) => e.fmt(f),
            Self::Skeleton(e) => e.fmt(f),
            Self::TiedSources(rows) => write!(f, "source rows tied {rows:?}"),
            Self::Vote(i) => write!(f, "invalid root attachment vote {i}"),
            Self::MissingShared(i, j) => write!(f, "missing shared mass for {i} and {j}"),
            Self::MissingHead(i) => write!(f, "missing head on joint {i}"),
        }
    }
}
impl std::error::Error for Error {}

/// Evidence for the winning target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Explicit choice, ordinary name, segment or limb twist.
    Direct(Reason),
    /// Compatible heads within the caller's radius.
    Position,
    /// Fraction along a hair or skirt path.
    Swing,
    /// Explicit path selection, identified by original target tip.
    SelectedPath(usize),
    /// Nearest eligible cloth joint.
    Cloth,
    /// Original source row with its own match, skipping inherited links.
    Ancestor(usize),
}

/// A decision requiring review. Group details live once in the proposals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    /// A stronger rule tied.
    Direct(Reason, Vec<usize>),
    /// Equidistant compatible heads in target index order.
    Position(Vec<usize>),
    /// Absent or unusable evidence.
    Gap(Gap),
    /// See the proposal for this source root and the affected joint.
    Chain(usize),
}

/// Final result for a source joint.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// A single winner.
    Match {
        /// Original target row.
        target: usize,
        /// How this joint acquired the target.
        method: Method,
        /// Head separation in metres for position and twist decisions.
        distance: Option<f64>,
    },
    /// A tie, unsupported comparison or missing evidence.
    Review(Issue),
    /// Manual exclusion.
    Excluded,
}

/// Intake decisions plus independent strand evidence for later host policy.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolution {
    /// One decision per original source joint.
    pub rows: Vec<Decision>,
    /// Source groups including rejected candidates.
    pub groups: Vec<Chain>,
    /// Offers for eligible groups, even if position won for some members.
    pub proposals: Vec<Proposal>,
    /// One reach record per proposal, before any host decision to keep bones.
    pub reach: Vec<Reach>,
}

fn anchor_match(row: &Outcome) -> Option<usize> {
    match row {
        Outcome::Matched {
            reason: Reason::NearestOnLimb | Reason::NearbyTwist,
            ..
        } => None,
        Outcome::Matched { target, .. } => Some(*target),
        _ => None,
    }
}

// Mask only the chain stage. A cut through an attachment invalidates shared
// mass below it until another body anchor intervenes.
fn masked<'a>(
    rig: &'a Skeleton,
    rows: &[Evidence],
    mask: &[bool],
    limits: Limits,
) -> Result<Chains<'a>, ChainError> {
    let mut copy = rows.to_vec();
    let mut cut = vec![false; rows.len()];
    for &i in &rig.parent_first {
        if mask[i] {
            copy[i].role = Role::Protected;
        }
        cut[i] = match copy[i].role {
            Role::Protected => true,
            Role::Body(_) => false,
            _ => rig.bones()[i].parent.is_some_and(|p| cut[p]),
        };
        if cut[i] {
            copy[i].shared = 0.;
        }
    }
    Chains::analyze(rig, &copy, limits)
}

#[derive(Default)]
struct Positions {
    // Choose the narrowest inclusive slab at query time. A rig can be
    // nearly flat on any one axis, even among joints of a single role.
    axes: [Vec<(f64, usize)>; 3],
    missing: Vec<&'static str>,
}

fn side(rig: &Skeleton, i: usize) -> &'static str {
    rig.bones()[i]
        .label()
        .map_or("", |name| names::sided(&names::word(name)).1)
}

impl Positions {
    fn nearest(
        &self,
        rig: &Skeleton,
        sides: &[&str],
        source: &Skeleton,
        i: usize,
        radius: f64,
    ) -> Result<Option<(usize, f64)>, Issue> {
        let s = side(source, i);
        let compatible = |t: &str| s.is_empty() || t.is_empty() || s == t;
        if self.missing.iter().any(|t| compatible(t)) {
            return Err(Issue::Gap(Gap::MissingHead));
        }
        if self.axes[0].is_empty() {
            return Ok(None);
        }
        let [x, y, z] = source.bones()[i]
            .rest
            .ok_or(Issue::Gap(Gap::MissingHead))?
            .head;
        let mut candidates = &self.axes[0][..];
        for (axis, q) in self.axes.iter().zip([x, y, z]) {
            let start = axis.partition_point(|&(v, _)| q - v > radius);
            let end = axis.partition_point(|&(v, _)| v - q <= radius);
            if end - start < candidates.len() {
                candidates = &axis[start..end];
                if candidates.is_empty() {
                    return Ok(None);
                }
            }
        }
        let mut min = radius;
        let mut best = None;
        let mut ties = Vec::new();
        for &(_, j) in candidates {
            if !compatible(sides[j]) {
                continue;
            }
            let [a, b, c] = rig.bones()[j].rest.unwrap().head;
            let d = (x - a).hypot(y - b).hypot(z - c);
            if d > min {
                continue;
            }
            if d < min || best.is_none() {
                ties.clear();
                best = Some(j);
                min = d;
            } else {
                ties.push(j);
            }
        }
        if ties.is_empty() {
            Ok(best.map(|j| (j, min)))
        } else {
            ties.extend(best);
            ties.sort_unstable();
            Err(Issue::Position(ties))
        }
    }
}

/// Immutable target indices and weight analysis reusable across requests.
pub struct Intake<'a> {
    matcher: Matcher<'a>,
    target: Chains<'a>,
    evidence: Vec<Evidence>,
    positions: [Positions; 2],
    sides: Vec<&'static str>,
    rules: Rules,
}

impl<'a> Intake<'a> {
    /// Validate target summaries and index one target revision.
    pub fn new(target: &'a Skeleton, rows: &[Evidence], rules: Rules) -> Result<Self, Error> {
        if !rules.radius.is_finite() || rules.radius < 0. {
            return Err(MatchError::InvalidRadius.into());
        }
        if !(0.0..=1.0).contains(&rules.min_drop) {
            return Err(ChainError::Limits.into());
        }
        let analysis = Chains::analyze(target, rows, rules.weights)?;
        let mut positions = [Positions::default(), Positions::default()];
        let sides: Vec<_> = (0..rows.len()).map(|i| side(target, i)).collect();
        for (i, row) in rows.iter().enumerate() {
            if row.role == Role::Protected {
                continue;
            }
            let index = &mut positions[matches!(row.role, Role::Body(_)) as usize];
            match target.bones()[i].rest {
                Some(r) => {
                    for (axis, x) in index.axes.iter_mut().zip(r.head) {
                        axis.push((x, i));
                    }
                }
                None => {
                    if !index.missing.contains(&sides[i]) {
                        index.missing.push(sides[i]);
                    }
                }
            }
        }
        for index in &mut positions {
            for axis in &mut index.axes {
                axis.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
        Ok(Self {
            matcher: Matcher::new(target),
            target: analysis,
            evidence: rows.to_vec(),
            positions,
            sides,
            rules,
        })
    }

    /// Enable [Matcher::with_hierarchy] for rigs with reliable parenting.
    pub fn with_hierarchy(mut self) -> Self {
        self.matcher = self.matcher.with_hierarchy();
        self
    }

    /// Target structural groups before source-dependent masking.
    pub fn target(&self) -> &Chains<'a> {
        &self.target
    }

    /// Resolve a source in its supplied hierarchy. Explicit choices take
    /// precedence. Multiple source rows may resolve to the same target.
    pub fn resolve(
        &self,
        source: &Skeleton,
        rows: &[Evidence],
        choices: &[Choice],
    ) -> Result<Resolution, Error> {
        self.resolve_with_paths(source, rows, choices, &[])
    }

    /// Select a coherent path for each specified strand. Validate paths
    /// after explicit joint choices. A selected path takes precedence over
    /// positional fallback for its eligible members.
    pub fn resolve_with_paths(
        &self,
        source: &Skeleton,
        rows: &[Evidence],
        choices: &[Choice],
        paths: &[PathChoice],
    ) -> Result<Resolution, Error> {
        let direct = self.direct(source, choices)?;
        self.finish(source, rows, &direct, paths)
    }

    fn direct(&self, source: &Skeleton, choices: &[Choice]) -> Result<Vec<Outcome>, Error> {
        Ok(self.matcher.direct(
            source,
            choices,
            Twists::Nearest {
                same_name_within: self.rules.radius,
            },
        )?)
    }

    fn finish(
        &self,
        source: &Skeleton,
        rows: &[Evidence],
        direct: &[Outcome],
        paths: &[PathChoice],
    ) -> Result<Resolution, Error> {
        let mut analysis = Chains::analyze(source, rows, self.rules.weights)?;
        let mut mine = vec![false; rows.len()];
        let mut theirs = vec![false; self.evidence.len()];
        for (i, d) in direct.iter().enumerate() {
            if let Some(t) = anchor_match(d) {
                mine[i] = !matches!(rows[i].role, Role::Body(_));
                theirs[t] = !matches!(self.evidence[t].role, Role::Body(_));
            } else if matches!(d, Outcome::Excluded | Outcome::Ambiguous { .. }) {
                mine[i] = true;
            }
            mine[i] &= rows[i].role != Role::Protected;
        }
        if mine.contains(&true) {
            analysis = masked(source, rows, &mine, self.rules.weights)?;
        }
        let temporary;
        let target = if theirs.contains(&true) {
            temporary = masked(self.target.rig, &self.evidence, &theirs, self.rules.weights)?;
            &temporary
        } else {
            &self.target
        };
        let proposals = analysis.suggest_with_paths(
            target,
            Mode::Intake {
                min_drop: self.rules.min_drop,
            },
            paths,
        )?;
        let mut links = proposed_rows(&analysis, &proposals, paths);
        let mut result = vec![Decision::Excluded; rows.len()];
        for &i in &source.parent_first {
            let link = links[i].take();
            let own = self.own(source, i, rows[i].role, &direct[i], link);
            result[i] = match own {
                Ok(decision) => decision,
                Err(gap) => inherit(source.bones()[i].parent, &result, gap),
            };
        }
        let reach = reach::measure(&analysis, target, &proposals);
        Ok(Resolution {
            rows: result,
            groups: analysis.groups,
            proposals,
            reach,
        })
    }

    // Only ordinary gaps are eligible to inherit. An explicit exclusion,
    // a tie or missing measurement is already a complete decision.
    fn own(
        &self,
        source: &Skeleton,
        i: usize,
        role: Role,
        direct: &Outcome,
        link: Option<Offer>,
    ) -> Result<Decision, Gap> {
        let gap = match direct {
            Outcome::Excluded => return Ok(Decision::Excluded),
            Outcome::Ambiguous { candidates, reason } => {
                return Ok(Decision::Review(Issue::Direct(*reason, candidates.clone())));
            }
            Outcome::Matched { target, reason } => {
                let distance = if matches!(reason, Reason::NearbyTwist | Reason::NearestOnLimb) {
                    let [x, y, z] = source.bones()[i].rest.unwrap().head;
                    let [a, b, c] = self.target.rig.bones()[*target].rest.unwrap().head;
                    Some((x - a).hypot(y - b).hypot(z - c))
                } else {
                    None
                };
                return Ok(Decision::Match {
                    target: *target,
                    method: Method::Direct(*reason),
                    distance,
                });
            }
            Outcome::Unresolved { gap, .. } => *gap,
        };
        if matches!(gap, Gap::MissingHead | Gap::DistanceOverflow) || role == Role::Protected {
            return Ok(Decision::Review(Issue::Gap(gap)));
        }
        if let Some(Offer {
            explicit: true,
            decision,
        }) = link
        {
            return Ok(decision);
        }
        if role != Role::Unknown {
            let index = &self.positions[matches!(role, Role::Body(_)) as usize];
            match index.nearest(self.target.rig, &self.sides, source, i, self.rules.radius) {
                Ok(Some((target, d))) => {
                    return Ok(Decision::Match {
                        target,
                        method: Method::Position,
                        distance: Some(d),
                    });
                }
                Err(issue) => return Ok(Decision::Review(issue)),
                Ok(None) => (),
            }
        }
        link.map(|o| o.decision).ok_or(gap)
    }
}

struct Offer {
    explicit: bool,
    decision: Decision,
}

fn proposed_rows(
    analysis: &Chains<'_>,
    proposals: &[Proposal],
    paths: &[PathChoice],
) -> Vec<Option<Offer>> {
    let selected: std::collections::HashMap<_, _> =
        paths.iter().map(|p| (p.source, p.tip)).collect();
    let mut links: Vec<_> = (0..analysis.rig.bones().len()).map(|_| None).collect();
    for (group, p) in analysis
        .groups
        .iter()
        .filter(|g| g.status == Status::Free)
        .zip(proposals)
    {
        debug_assert_eq!(group.root, p.root);
        let tip = selected.get(&p.root);
        let offer = |decision| {
            Some(Offer {
                explicit: tip.is_some(),
                decision,
            })
        };
        let review = || offer(Decision::Review(Issue::Chain(p.root)));
        let (joints, method) = match &p.mapping {
            Ok(Mapping::Swing { joints, .. }) => (
                joints,
                tip.map_or(Method::Swing, |&i| Method::SelectedPath(i)),
            ),
            Ok(Mapping::Cloth(joints)) => (joints, Method::Cloth),
            Err(Review::NoTarget | Review::NearBody | Review::NotHanging) => continue,
            Err(_) => {
                for &i in &group.members {
                    links[i] = review();
                }
                continue;
            }
        };
        for j in joints {
            links[j.source] = match j.target {
                Ok(target) => offer(Decision::Match {
                    target,
                    method,
                    distance: None,
                }),
                Err(Review::NoTarget | Review::NearBody | Review::NotHanging) => None,
                Err(_) => review(),
            };
        }
    }
    links
}

fn inherit(parent: Option<usize>, rows: &[Decision], gap: Gap) -> Decision {
    if let Some(p) = parent
        && let Decision::Match { target, method, .. } = rows[p]
    {
        let owner = if let Method::Ancestor(a) = method {
            a
        } else {
            p
        };
        Decision::Match {
            target,
            method: Method::Ancestor(owner),
            distance: None,
        }
    } else {
        Decision::Review(Issue::Gap(gap))
    }
}
