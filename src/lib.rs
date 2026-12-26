//! In-memory skeleton correspondence and pose retargeting.
//!
//! The **source** receives motion. The **target** drives it. Supply absolute
//! [rest frames](Rest) in metres with +Z up, +X left and −Y forward. Use
//! original row indices throughout. Convert host coordinates before matching.
//!
//! 1. Validate both forests with [Skeleton::new]. Index the target once
//!    with [Matcher::new]. Keep [Outcome] rows for review and apply [Choice]
//!    overrides on the next preview.
//! 2. For weighted imports, [chains::Chains] inspects strands and
//!    [intake::Intake] resolves the correspondence. Host code supplies weight
//!    summaries and chooses how to handle ties.
//! 3. Use [Outcome::structural_target] or [intake::Prepared::holders] to
//!    select [pose::Binding] rows. Align rest poses with [pose::align].
//! 4. Compile [pose::Plan] for disjoint reaches or [pose::ContactPlan] for
//!    simultaneous point contacts. Reuse a [pose::Workspace] per stream.
//!    Inspect reports before applying transforms.
//!
//! For custom bone conventions, analyze **both** rigs with [naming]
//! before indexing. Keep the resulting labels and evidence for review.
//!
//! Scene evaluation, skinning, file formats and edits belong to callers.

// Exercise the repository examples without embedding repository-relative
// Markdown links into the generated API documentation.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

#[cfg(doctest)]
#[doc = include_str!("../docs/WORKFLOWS.md")]
struct Workflows;

#[cfg(doctest)]
#[doc = include_str!("../docs/NAMING.md")]
struct Naming;

pub mod chains;
pub mod intake;
mod matching;
mod names;
pub mod naming;
pub mod pose;
mod skeleton;

pub use matching::{Choice, Gap, MatchError, Matcher, Outcome, Reason, Twists};
pub use skeleton::{Bone, Rest, Skeleton, SkeletonError};
