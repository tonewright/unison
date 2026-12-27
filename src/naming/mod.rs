//! Author-defined, reversible bone naming. Compile once per convention,
//! analyze once per skeleton revision and reuse the result across previews.
//! Roles are shared between profiles. Spellings are local to each profile.
//! See [profiles] for starting points.

mod compile;
mod definition;
mod helper;
pub mod profiles;
mod rename;
mod rig;
mod template;
pub use compile::{CompiledProfile, FormatError, ProfileError};
pub use definition::{BoneRule, ChainRule, Formats, NamingProfile, Sides};
pub use helper::{Helper, HelperPlacement};
pub use rename::{RenameIssue, RenameOptions, RenamePlan, RenameRow};
pub use rig::{Detection, NameReview, NameRow, NamedSkeleton, ProfileScore, detect};

use std::sync::Arc;

/// An open vocabulary. Use the same key on both rigs for the same meaning.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct BoneRole(Arc<str>);

impl BoneRole {
    /// Construct a key. Profile compilation validates declared keys.
    pub fn new(key: &str) -> Self {
        Self(key.into())
    }
    /// The original semantic key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Anatomical side, from the subject's perspective.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Side {
    /// Subject's left.
    Left,
    /// Subject's right.
    Right,
}

/// A joint's meaning, independent of spelling and row index.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct BoneIdentity {
    /// Shared role.
    pub role: BoneRole,
    /// Absent for a central or unsided rule.
    pub side: Option<Side>,
    /// One-based semantic index, independent of the written number.
    pub segment: Option<u32>,
}

/// Two one-based local numbers in one skeleton. Matching numbers on two
/// rigs provide no evidence that the underlying chains correspond.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct ChainNumbers {
    /// Local chain number.
    pub chain: u32,
    /// Joint number within that chain.
    pub joint: u32,
}

/// A reversible local label. The family identifies the naming rule.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct ChainAddress {
    /// Shared family key from the profile.
    pub family: BoneRole,
    /// Optional side given by the name.
    pub side: Option<Side>,
    /// Rig-local numbers.
    pub numbers: ChainNumbers,
}

/// Result for one original label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NameResolution {
    /// One distinct interpretation. For a local address this identifies
    /// the family and side. See [NameRow::address] for both numbers.
    Recognized(BoneIdentity),
    /// Multiple distinct interpretations in identity order.
    Ambiguous(Vec<BoneIdentity>),
    /// No rule matched. Still eligible for literal correspondence.
    Unknown,
    /// Missing or blank label.
    Unnamed,
    /// Reserved by the convention.
    Protected,
}

impl NameResolution {
    /// Borrow the sole interpretation, if any.
    pub fn unique(&self) -> Option<&BoneIdentity> {
        if let Self::Recognized(id) = self {
            Some(id)
        } else {
            None
        }
    }
}

/// How a particular interpretation was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameEvidence {
    /// Rule key in the merged profile.
    pub rule: BoneRole,
    /// Alias index in declaration order. Absent for the preferred spelling.
    pub alias: Option<usize>,
    /// Meaning produced by this rule.
    pub identity: BoneIdentity,
    /// Both local indices when this hit comes from a two-number template.
    pub numbers: Option<ChainNumbers>,
}
pub(crate) use rig::Key;
