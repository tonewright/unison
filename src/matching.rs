use std::{collections::HashMap, fmt};

use crate::{Bone, Skeleton, names};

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
    fn unresolved(gap: Gap) -> Self {
        Self::Unresolved {
            gap,
            ancestor: None,
        }
    }

    fn from_candidates(candidates: Vec<usize>, reason: Reason) -> Self {
        match candidates.as_slice() {
            [] => Self::unresolved(Gap::NoCandidate),
            &[target] => Self::Matched { target, reason },
            _ => Self::Ambiguous { candidates, reason },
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

/// Reusable lookup for one immutable target. Candidate order comes from
/// the target rows and never depends on hash table iteration.
pub struct Matcher<'a> {
    target: &'a Skeleton,
    hierarchy: Option<(Vec<usize>, Vec<usize>)>,
    words: HashMap<String, Vec<usize>>,
    twists: HashMap<String, Vec<usize>>,
}

impl<'a> Matcher<'a> {
    /// Index a validated target once per rig revision.
    pub fn new(target: &'a Skeleton) -> Self {
        let mut words = HashMap::<_, Vec<_>>::new();
        let mut twists = HashMap::<_, Vec<_>>::new();
        for (i, bone) in target.bones().iter().enumerate() {
            let Some(name) = bone.label() else { continue };
            if names::chain(name) {
                continue;
            }
            let word = names::word(name);
            if let Some(limb) = names::limb(&word) {
                twists.entry(limb).or_default().push(i);
            }
            words.entry(word).or_default().push(i);
        }
        Self {
            target,
            hierarchy: None,
            words,
            twists,
        }
    }

    /// Narrow tied ordinary names to descendants of the closest matched
    /// ancestor. No evidence or no compatible branch leaves the tie intact.
    /// Ambiguity and exclusions block inheritance. Enable only on intact rigs.
    pub fn with_hierarchy(mut self) -> Self {
        self.hierarchy = Some(crate::skeleton::intervals(self.target));
        self
    }

    /// Match every source independently by default. Explicit choices precede automatic
    /// rules. Ordinary literal names precede aliases, then segment fallback.
    /// Chains and twists use separate rules even for identical labels.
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

        let mut manual = vec![None; source.bones().len()];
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
            .zip(manual)
            .map(|(bone, choice)| match choice {
                Some(Choice::Pair { target, .. }) => Outcome::Matched {
                    target,
                    reason: Reason::Override,
                },
                Some(Choice::Exclude(_)) => Outcome::Excluded,
                None => self.automatic(bone, twists),
            })
            .collect();
        if let Some((enter, exit)) = &self.hierarchy {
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
                        .filter(|&j| enter[p] < enter[j] && enter[j] < exit[p])
                        .collect();
                    if !inside.is_empty() && inside.len() < candidates.len() {
                        rows[i] = Outcome::from_candidates(inside, Reason::Hierarchy);
                    }
                }
                anchor[i] = match rows[i] {
                    Outcome::Matched {
                        reason: Reason::Limb | Reason::NearestOnLimb | Reason::NearbyTwist,
                        ..
                    }
                    | Outcome::Unresolved { .. } => parent,
                    Outcome::Matched { target, .. } => Some(target),
                    _ => None,
                };
            }
        }
        Ok(rows)
    }

    fn automatic(&self, bone: &Bone, twists: Twists) -> Outcome {
        let Some(name) = bone.label() else {
            return Outcome::unresolved(Gap::Unnamed);
        };
        if names::chain(name) {
            return Outcome::unresolved(Gap::Chain);
        }
        // Ordinary literal hits need neither alias normalization nor a
        // candidate allocation. A tool alias for a twist is indexed under
        // its canonical twist name, so it cannot pass the literal check.
        if !name.contains(" twist ")
            && let [target] = self.indices(name)
            && self.target.bones()[*target].label() == Some(name)
        {
            return Outcome::Matched {
                target: *target,
                reason: Reason::Exact,
            };
        }
        let word = names::word(name);
        if let Some(limb) = names::limb(&word) {
            return match twists {
                Twists::Defer => Outcome::unresolved(Gap::Twist),
                Twists::Limb => {
                    Outcome::from_candidates(self.indices(&limb).to_vec(), Reason::Limb)
                }
                Twists::Nearest { same_name_within } => self
                    .nearest(bone, &word, &limb, same_name_within)
                    .unwrap_or_else(Outcome::unresolved),
            };
        }

        let candidates = self.indices(&word);
        if candidates.is_empty()
            && let Some(base) = names::segment_base(&word)
        {
            return Outcome::from_candidates(self.indices(base).to_vec(), Reason::Segment);
        }
        let exact: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|&i| self.target.bones()[i].label() == Some(name))
            .collect();
        if exact.is_empty() {
            Outcome::from_candidates(candidates.to_vec(), Reason::Alias)
        } else {
            Outcome::from_candidates(exact, Reason::Exact)
        }
    }

    fn indices(&self, word: &str) -> &[usize] {
        self.words.get(word).map_or(&[], Vec::as_slice)
    }

    fn nearest(&self, bone: &Bone, word: &str, limb: &str, radius: f64) -> Result<Outcome, Gap> {
        let distance = |i: usize| {
            let [x, y, z] = bone.rest.ok_or(Gap::MissingHead)?.head;
            let [a, b, c] = self.target.bones()[i].rest.ok_or(Gap::MissingHead)?.head;
            let d = (x - a).hypot(y - b).hypot(z - c);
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
