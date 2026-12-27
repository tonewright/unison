use super::{BoneIdentity, ChainAddress, CompiledProfile, NameEvidence, NameResolution, Side};
use crate::{
    Skeleton,
    chains::{Kind, Role},
    names,
};
use std::{borrow::Cow, collections::HashSet, ops::Deref, sync::Arc};

/// Why this row is ineligible for automatic correspondence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum NameReview {
    /// Explicitly reserved by the convention.
    Protected,
    /// Resembles a known family, but is malformed or lacks required fields.
    UnsupportedForm,
    /// Several possible identities.
    Ambiguous,
    /// Local address with no automatic strand policy.
    LocalGroup,
}

/// Cached analysis for one row. The original spelling remains in the skeleton.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameRow {
    /// Distinct interpretations.
    pub resolution: NameResolution,
    /// Matching declarations, including equivalent aliases.
    pub evidence: Vec<NameEvidence>,
    /// Base identity used by twist matching.
    pub limb: Option<BoneIdentity>,
    /// Local strand classification, when declared.
    pub chain: Option<Kind>,
    /// True for local chain labels, including the historical chain guard.
    pub local: bool,
    /// Specific reason for blocking automatic matching.
    pub review: Option<NameReview>,
    /// Disallow positional guesses and inherited matches in intake.
    pub direct_only: bool,
}

impl NameRow {
    /// Complete address only for a single interpretation with two indices.
    pub fn address(&self) -> Option<ChainAddress> {
        let id = self.resolution.unique()?;
        let numbers = self.evidence.first()?.numbers?;
        Some(ChainAddress {
            family: id.role.clone(),
            side: id.side,
            numbers,
        })
    }

    /// Ties, reserved controls and review-only families block automatic matches.
    pub fn blocked(&self) -> bool {
        self.review.is_some()
    }
}

/// Original skeleton with immutable naming evidence. Dereferences to
/// [Skeleton] for matching, intake, rest alignment and pose planning.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedSkeleton(Skeleton);

impl Deref for NamedSkeleton {
    type Target = Skeleton;
    fn deref(&self) -> &Skeleton {
        &self.0
    }
}

impl NamedSkeleton {
    /// Name of the selected convention.
    pub fn profile(&self) -> &str {
        &self.0.naming.as_ref().unwrap().0
    }
    /// One analysis per original bone, in input order.
    pub fn rows(&self) -> &[NameRow] {
        &self.0.naming.as_ref().unwrap().1
    }
}

impl CompiledProfile {
    /// Analyze a snapshot. Labels and row indices are preserved. Use
    /// [Self::analyze_owned] when the caller can transfer the skeleton.
    pub fn analyze(&self, rig: &Skeleton) -> NamedSkeleton {
        self.analyze_owned(rig.clone())
    }
    /// Attach evidence without cloning the input bones.
    pub fn analyze_owned(&self, mut rig: Skeleton) -> NamedSkeleton {
        let rows = rig
            .bones()
            .iter()
            .map(|b| self.analyze_label(b.name.as_deref().unwrap_or("")))
            .collect();
        rig.naming = Some(Arc::new((self.name().into(), rows)));
        NamedSkeleton(rig)
    }
    /// Resolve one label with local addresses and rig-independent role hints.
    pub fn analyze_label(&self, label: &str) -> NameRow {
        let (resolution, evidence, mut review) = match self.lookup(label) {
            Ok((resolution, hits)) => (resolution, hits, None),
            Err(reason) => (NameResolution::Protected, vec![], Some(reason)),
        };
        let id = resolution.unique();
        let hints = id.and_then(|id| self.hints.get(&id.role));
        let chain = hints.and_then(|h| h.chain);
        let limb = id.zip(hints).and_then(|(id, h)| {
            Some(BoneIdentity {
                role: h.twist.clone()?,
                side: id.side,
                segment: None,
            })
        });
        let local = evidence.iter().any(|e| e.numbers.is_some())
            || chain.is_some()
            || self.legacy && names::chain(label);
        if matches!(resolution, NameResolution::Ambiguous(_)) {
            review = Some(NameReview::Ambiguous);
        } else if local && chain.is_none() && id.is_some() {
            review = Some(NameReview::LocalGroup);
        }
        let direct_only = id.is_some_and(|id| {
            (!self.definition().helpers.is_empty() && id.helper().is_some())
                || (!self.direct_only.is_empty()
                    && evidence.iter().any(|e| self.direct_only.contains(&e.rule)))
        });
        NameRow {
            direct_only,
            review,
            resolution,
            evidence,
            chain,
            limb,
            local,
        }
    }
}

/// Keep literal, semantic and historical lookups disjoint even for labels
/// containing separators or text that looks like a canonical role.
#[derive(Debug, Hash, Eq, PartialEq)]
pub(crate) enum Key<'a> {
    Legacy(Cow<'a, str>),
    Literal(&'a str),
    Identity(&'a BoneIdentity),
    // A twist is local to its declared driver, even when two profiles
    // reuse the same twist role or an ordinary joint has the same label.
    Twist(&'a BoneIdentity, &'a BoneIdentity),
}

impl<'a> Key<'a> {
    pub(crate) fn limb(&self) -> Option<Key<'a>> {
        match self {
            Key::Legacy(w) => names::limb(w).map(|s| Key::Legacy(Cow::Owned(s))),
            Key::Twist(_, limb) => Some(Key::Identity(limb)),
            _ => None,
        }
    }
}

impl Skeleton {
    /// Name evidence if a profile was applied, including after rest edits.
    pub fn name_row(&self, i: usize) -> Option<&NameRow> {
        self.naming.as_ref()?.1.get(i)
    }
    pub(crate) fn blocked(&self, i: usize) -> bool {
        self.name_row(i).is_some_and(NameRow::blocked)
    }
    pub(crate) fn direct_only(&self, i: usize) -> bool {
        self.name_row(i).is_some_and(|row| row.direct_only)
    }
    pub(crate) fn local(&self, i: usize, label: &str) -> bool {
        self.name_row(i)
            .map_or_else(|| names::chain(label), |r| r.local)
    }
    pub(crate) fn key<'a>(&'a self, i: usize, label: &'a str) -> Key<'a> {
        match self.name_row(i) {
            Some(row) => match (row.resolution.unique(), &row.limb) {
                (Some(id), Some(limb)) => Key::Twist(id, limb),
                (Some(id), None) => Key::Identity(id),
                (None, _) => Key::Literal(label),
            },
            None => Key::Legacy(Cow::Owned(names::word(label))),
        }
    }
    pub(crate) fn side(&self, i: usize) -> &'static str {
        match self.name_row(i) {
            Some(row) => suffix(row.resolution.unique().and_then(|id| id.side)),
            None => self.bones()[i].label().map_or("", names::side),
        }
    }
    pub(crate) fn role(&self, i: usize, role: Role) -> Role {
        match self.name_row(i) {
            Some(row) if row.blocked() || row.direct_only && !matches!(role, Role::Body(_)) => {
                Role::Protected
            }
            Some(row) if role == Role::Unknown => row.chain.map_or(role, Role::Strand),
            _ => role,
        }
    }
    // Only anatomical roles consumed by the pose solver become solver labels.
    pub(crate) fn pose_word(&self, i: usize) -> String {
        let Some(row) = self.name_row(i) else {
            return names::word(self.bones()[i].label().unwrap_or(""));
        };
        if row.local || row.limb.is_some() {
            return String::new();
        }
        let Some(id) = row.resolution.unique() else {
            return String::new();
        };
        match id.role.as_str() {
            "upper_arm" | "forearm" | "hand" | "thigh" | "calf" | "foot" | "toe" | "clavicle"
            | "hips" | "spine" | "chest" | "neck" | "head" => canonical(id),
            _ => String::new(),
        }
    }
    pub(crate) fn pair(&self, i: usize) -> Option<((String, Option<u32>), usize)> {
        if let Some(row) = self.name_row(i) {
            if row.local {
                return None;
            }
            let id = row.resolution.unique()?;
            return Some((
                (id.role.as_str().to_owned(), id.segment),
                usize::from(id.side? == Side::Right),
            ));
        }
        let word = self.pose_word(i);
        let (base, side) = names::sided(&word);
        (!side.is_empty()).then(|| ((base.to_owned(), None), usize::from(side == ".R")))
    }
}

fn suffix(side: Option<Side>) -> &'static str {
    match side {
        Some(Side::Left) => ".L",
        Some(Side::Right) => ".R",
        None => "",
    }
}
fn canonical(id: &BoneIdentity) -> String {
    let mut name = id.role.as_str().replace('_', " ");
    if let Some(n) = id.segment {
        name.push(' ');
        name.push_str(&n.to_string())
    }
    name.push_str(suffix(id.side));
    name
}

/// Counts over distinct nonblank original labels. Duplicated joints do not vote twice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileScore {
    /// Index into the supplied profiles.
    pub profile: usize,
    /// Uniquely recognized labels.
    pub recognized: usize,
    /// Labels with multiple meanings.
    pub ambiguous: usize,
    /// Reserved labels.
    pub protected: usize,
    /// Unrecognized labels.
    pub unknown: usize,
}

/// Advisory comparison. No profile is applied implicitly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detection {
    /// Descending unique recognitions. Equal counts retain input order.
    pub scores: Vec<ProfileScore>,
    /// Original profile index only for a unique leader meeting the requested minimum.
    pub suggested: Option<usize>,
}

/// Compare each convention once per distinct nonblank label. No suggestion
/// for ties or zero hits, even if `minimum` is zero.
pub fn detect(rig: &Skeleton, profiles: &[&CompiledProfile], minimum: usize) -> Detection {
    let labels: HashSet<_> = rig.bones().iter().filter_map(|b| b.label()).collect();
    let mut scores: Vec<_> = profiles
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut s = ProfileScore {
                profile: i,
                recognized: 0,
                ambiguous: 0,
                protected: 0,
                unknown: 0,
            };
            for label in &labels {
                match p.parse(label) {
                    NameResolution::Recognized(_) => s.recognized += 1,
                    NameResolution::Ambiguous(_) => s.ambiguous += 1,
                    NameResolution::Protected => s.protected += 1,
                    _ => s.unknown += 1,
                }
            }
            s
        })
        .collect();
    scores.sort_by_key(|s| std::cmp::Reverse(s.recognized));
    let suggested = scores
        .first()
        .filter(|s| {
            s.recognized >= minimum.max(1)
                && scores
                    .get(1)
                    .is_none_or(|next| next.recognized < s.recognized)
        })
        .map(|s| s.profile);
    Detection { scores, suggested }
}
