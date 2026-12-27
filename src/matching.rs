use std::{borrow::Cow, collections::HashMap, fmt};

use crate::naming::{Key, NamedSkeleton};
use crate::{Bone, Skeleton, names, skeleton::Subtrees};

/// An explicit decision on one source index. Targets are never reserved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Match this source even if the labels disagree.
    Pair {
        /// Original source row.
        source: usize,
        /// Original target row.
        target: usize,
    },
    /// Leave this source row unmapped.
    Exclude(usize),
}

/// A twist number is local to a rig. Choose a policy for these joints.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Twists {
    /// Require a manual choice.
    #[default]
    Defer,
    /// Map directly to the corresponding limb, as for name-only intake.
    Limb,
    /// Use aligned absolute heads. Prefer the same canonical twist within
    /// the specified radius, otherwise minimize distance along that limb.
    Nearest {
        /// Inclusive radius in metres. Must be finite and nonnegative.
        same_name_within: f64,
    },
}

/// Evidence behind a match or a set of equally supported candidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Caller supplied the pair.
    Override,
    /// Identical original names.
    Exact,
    /// Same canonical body label after reading tool spellings.
    Alias,
    /// A literal or alias tie narrowed by a matched ancestor.
    Hierarchy,
    /// A numbered neck or spine maps to its unnumbered counterpart.
    Segment,
    /// A twist maps to its limb by name only.
    Limb,
    /// A twist has the same canonical name within the chosen radius.
    NearbyTwist,
    /// Nearest head among the limb and its twists on the same side.
    NearestOnLimb,
}

/// What prevented an automatic match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// Absent or whitespace-only name.
    Unnamed,
    /// No corresponding target.
    NoCandidate,
    /// Local chain labels cannot establish identity.
    Chain,
    /// The caller deferred twist matching.
    Twist,
    /// A required head was absent.
    MissingHead,
    /// A distance overflowed despite finite input coordinates.
    DistanceOverflow,
}

/// One result per original source row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// One target won at the strongest applicable rule.
    Matched {
        /// Original target row.
        target: usize,
        /// Winning rule.
        reason: Reason,
    },
    /// All best candidates, in target index order. No winner was selected.
    Ambiguous {
        /// Two or more target rows.
        candidates: Vec<usize>,
        /// Rule that tied.
        reason: Reason,
    },
    /// A gap with optional hierarchy context for review.
    Unresolved {
        /// Missing evidence or unsupported rule.
        gap: Gap,
        /// Nearest matched **source** ancestor, stopping at ambiguity or
        /// exclusion. A suggestion only, never an inherited match.
        ancestor: Option<usize>,
    },
    /// Explicitly left unmapped.
    Excluded,
}

impl Outcome {
    /// Target suitable for a structural pose binding, if any. Automatic
    /// twist matches describe weight destinations and leave the joint free
    /// for a twist driver. An explicit pair always counts as structural.
    pub fn structural_target(&self) -> Option<usize> {
        match self {
            Self::Matched {
                reason: Reason::Limb | Reason::NearbyTwist | Reason::NearestOnLimb,
                ..
            } => None,
            Self::Matched { target, .. } => Some(*target),
            _ => None,
        }
    }

    fn unresolved(gap: Gap) -> Self {
        Self::Unresolved {
            gap,
            ancestor: None,
        }
    }

    fn from_candidates<'a>(candidates: impl Into<Cow<'a, [usize]>>, reason: Reason) -> Self {
        let candidates = candidates.into();
        match candidates.as_ref() {
            [] => Self::unresolved(Gap::NoCandidate),
            &[target] => Self::Matched { target, reason },
            _ => Self::Ambiguous {
                candidates: candidates.into_owned(),
                reason,
            },
        }
    }
}

/// Invalid caller choices. No partial result is returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchError {
    /// Out-of-bounds source row.
    InvalidSource(usize),
    /// Out-of-bounds target row.
    InvalidTarget(usize),
    /// More than one decision for this source.
    RepeatedSource(usize),
    /// Negative or nonfinite twist radius.
    InvalidRadius,
}

impl fmt::Display for MatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSource(i) => write!(f, "invalid source row {i}"),
            Self::InvalidTarget(i) => write!(f, "invalid target row {i}"),
            Self::RepeatedSource(i) => write!(f, "multiple choices for source row {i}"),
            Self::InvalidRadius => write!(f, "twist radius must be finite and nonnegative"),
        }
    }
}

impl std::error::Error for MatchError {}

// Most names identify one target. Keep its index and original spelling in
// the bucket so a hit needs no separate list allocation or target bone read.
enum Candidates<'a> {
    One(usize, &'a str),
    Many(Vec<usize>),
}

impl Candidates<'_> {
    fn push(&mut self, index: usize) {
        match self {
            Self::One(first, _) => *self = Self::Many(vec![*first, index]),
            Self::Many(rows) => rows.push(index),
        }
    }

    fn indices(&self) -> &[usize] {
        match self {
            Self::One(i, _) => std::slice::from_ref(i),
            Self::Many(rows) => rows,
        }
    }
}

/// Reusable lookup for one immutable target. Candidate order comes from
/// the target rows and never depends on hash table iteration.
pub struct Matcher<'a> {
    target: &'a Skeleton,
    hierarchy: Option<Subtrees>,
    words: HashMap<Key<'a>, Candidates<'a>>,
    twists: HashMap<Key<'a>, Vec<usize>>,
}

impl<'a> Matcher<'a> {
    /// Index a validated target once per rig revision.
    pub fn new(target: &'a Skeleton) -> Self {
        let mut words = HashMap::<_, Candidates>::with_capacity(target.bones().len());
        let mut twists = HashMap::<_, Vec<_>>::new();
        for (i, bone) in target.bones().iter().enumerate() {
            let Some(name) = bone.label() else { continue };
            if target.blocked(i) || target.local(i, name) {
                continue;
            }
            let word = target.key(i, name);
            if let Some(limb) = word.limb() {
                twists.entry(limb).or_default().push(i);
            }
            words
                .entry(word)
                .and_modify(|rows| rows.push(i))
                .or_insert(Candidates::One(i, name));
        }
        Self {
            target,
            hierarchy: None,
            words,
            twists,
        }
    }

    /// Index an analyzed target. Use [Self::correspond_named] for a profiled source.
    pub fn from_named(target: &'a NamedSkeleton) -> Self {
        Self::new(target)
    }

    /// Compare cached identities, preserving original labels for exact ties.
    /// See [Self::correspond] for choices, order and errors.
    pub fn correspond_named(
        &self,
        source: &NamedSkeleton,
        choices: &[Choice],
        twists: Twists,
    ) -> Result<Vec<Outcome>, MatchError> {
        self.correspond(source, choices, twists)
    }

    /// Narrow tied ordinary names to descendants of the closest matched
    /// ancestor. No evidence or no compatible branch leaves the tie intact.
    /// Ambiguity and exclusions block inheritance. Enable only on intact rigs.
    pub fn with_hierarchy(mut self) -> Self {
        self.hierarchy = Some(Subtrees::new(self.target));
        self
    }

    /// Match every source independently by default. Explicit choices precede automatic
    /// rules. Ordinary literal names precede aliases, then segment fallback.
    /// Chains and twists use separate rules even for identical labels.
    /// Apply naming profiles to both rigs or neither. Plain and profiled
    /// keys are disjoint. Inspect [Skeleton::name_row] for profile-level ties.
    ///
    /// Returns an error for bad indices, repeated choices or an invalid radius.
    /// Neither skeleton is modified. Several rows may select the same target.
    pub fn correspond(
        &self,
        source: &Skeleton,
        choices: &[Choice],
        twists: Twists,
    ) -> Result<Vec<Outcome>, MatchError> {
        let mut results = self.direct(source, choices, twists)?;
        // Pass a suggestion down only through unresolved rows.
        for &i in &source.parent_first {
            let Some(p) = source.bones()[i].parent else {
                continue;
            };
            if source.blocked(i) {
                continue;
            }
            let suggestion = match results[p] {
                Outcome::Matched { .. } => Some(p),
                Outcome::Unresolved { ancestor, .. } => ancestor,
                _ => None,
            };
            if let Outcome::Unresolved { ancestor, .. } = &mut results[i] {
                *ancestor = suggestion;
            }
        }
        Ok(results)
    }

    pub(crate) fn direct(
        &self,
        source: &Skeleton,
        choices: &[Choice],
        twists: Twists,
    ) -> Result<Vec<Outcome>, MatchError> {
        if let Twists::Nearest { same_name_within } = twists
            && (!same_name_within.is_finite() || same_name_within < 0.0)
        {
            return Err(MatchError::InvalidRadius);
        }

        let mut manual = if choices.is_empty() {
            Vec::new()
        } else {
            vec![None; source.bones().len()]
        };
        for &choice in choices {
            let i = match choice {
                Choice::Pair { source, target } => {
                    if target >= self.target.bones().len() {
                        return Err(MatchError::InvalidTarget(target));
                    }
                    source
                }
                Choice::Exclude(source) => source,
            };
            let slot = manual.get_mut(i).ok_or(MatchError::InvalidSource(i))?;
            if slot.replace(choice).is_some() {
                return Err(MatchError::RepeatedSource(i));
            }
        }

        let mut rows: Vec<_> = source
            .bones()
            .iter()
            .enumerate()
            .map(|(i, bone)| match manual.get(i).copied().flatten() {
                Some(Choice::Pair { target, .. }) => Outcome::Matched {
                    target,
                    reason: Reason::Override,
                },
                Some(Choice::Exclude(_)) => Outcome::Excluded,
                None => self.automatic(source, i, bone, twists),
            })
            .collect();
        if let Some(tree) = &self.hierarchy {
            let mut anchor = vec![None; rows.len()];
            for &i in &source.parent_first {
                let parent = source.bones()[i].parent.and_then(|p| anchor[p]);
                if let Some(p) = parent
                    && let Outcome::Ambiguous {
                        candidates,
                        reason: Reason::Exact | Reason::Alias,
                    } = &rows[i]
                {
                    let inside: Vec<_> = candidates
                        .iter()
                        .copied()
                        .filter(|&j| p != j && tree.contains(p, j))
                        .collect();
                    if !inside.is_empty() && inside.len() < candidates.len() {
                        rows[i] = Outcome::from_candidates(inside, Reason::Hierarchy);
                    }
                }
                anchor[i] = match &rows[i] {
                    Outcome::Ambiguous { .. } | Outcome::Excluded => None,
                    Outcome::Unresolved { .. } if source.blocked(i) => None,
                    row => row.structural_target().or(parent),
                };
            }
        }
        Ok(rows)
    }

    fn automatic(&self, source: &Skeleton, i: usize, bone: &Bone, twists: Twists) -> Outcome {
        let Some(name) = bone.label() else {
            return Outcome::unresolved(Gap::Unnamed);
        };
        if source.blocked(i) {
            return Outcome::unresolved(Gap::NoCandidate);
        }
        if source.local(i, name) {
            return Outcome::unresolved(Gap::Chain);
        }
        // Ordinary literal hits need neither alias normalization nor a
        // candidate allocation. A tool alias for a twist is indexed under
        // its canonical twist name, so it cannot pass the literal check.
        if source.naming.is_none()
            && !names::is_twist(name)
            && let Some(Candidates::One(target, original)) =
                self.words.get(&Key::Legacy(Cow::Borrowed(name)))
            && *original == name
        {
            return Outcome::Matched {
                target: *target,
                reason: Reason::Exact,
            };
        }
        let word = source.key(i, name);
        if let Some(limb) = word.limb() {
            return match twists {
                Twists::Defer => Outcome::unresolved(Gap::Twist),
                Twists::Limb => Outcome::from_candidates(self.indices(&limb), Reason::Limb),
                Twists::Nearest { same_name_within } => self
                    .nearest(bone, &word, &limb, same_name_within)
                    .unwrap_or_else(Outcome::unresolved),
            };
        }

        let candidates = match self.words.get(&word) {
            Some(Candidates::One(target, original)) => {
                return Outcome::Matched {
                    target: *target,
                    reason: if *original == name {
                        Reason::Exact
                    } else {
                        Reason::Alias
                    },
                };
            }
            Some(Candidates::Many(rows)) => rows.as_slice(),
            None => {
                if let Key::Legacy(w) = &word
                    && let Some(base) = names::segment_base(w)
                {
                    return Outcome::from_candidates(
                        self.indices(&Key::Legacy(Cow::Borrowed(base))),
                        Reason::Segment,
                    );
                }
                return Outcome::unresolved(Gap::NoCandidate);
            }
        };
        let mut exact = candidates
            .iter()
            .copied()
            .filter(|&i| self.target.bones()[i].name.as_deref() == Some(name));
        let Some(first) = exact.next() else {
            return Outcome::from_candidates(candidates, Reason::Alias);
        };
        let Some(second) = exact.next() else {
            return Outcome::Matched {
                target: first,
                reason: Reason::Exact,
            };
        };
        Outcome::Ambiguous {
            candidates: [first, second].into_iter().chain(exact).collect(),
            reason: Reason::Exact,
        }
    }

    fn indices<'b>(&'b self, word: &Key<'b>) -> &'b [usize] {
        self.words.get(word).map_or(&[], Candidates::indices)
    }

    fn nearest(
        &self,
        bone: &Bone,
        word: &Key<'_>,
        limb: &Key<'_>,
        radius: f64,
    ) -> Result<Outcome, Gap> {
        let distance = |i: usize| {
            let source = bone.rest.ok_or(Gap::MissingHead)?.head;
            let target = self.target.bones()[i].rest.ok_or(Gap::MissingHead)?.head;
            let d = crate::skeleton::distance(source, target);
            d.is_finite().then_some(d).ok_or(Gap::DistanceOverflow)
        };
        let mut preferred = Vec::new();
        for &i in self.indices(word) {
            if distance(i)? <= radius {
                preferred.push(i);
            }
        }
        if !preferred.is_empty() {
            return Ok(Outcome::from_candidates(preferred, Reason::NearbyTwist));
        }

        let mut best = Vec::new();
        let mut min = f64::INFINITY;
        for &i in self
            .indices(limb)
            .iter()
            .chain(self.twists.get(limb).into_iter().flatten())
        {
            let d = distance(i)?;
            if d < min {
                best.clear();
                min = d;
            }
            if d == min {
                best.push(i);
            }
        }
        best.sort_unstable();
        Ok(Outcome::from_candidates(best, Reason::NearestOnLimb))
    }
}
