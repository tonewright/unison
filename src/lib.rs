//! In-memory rest skeletons. Indices always refer to the caller's original rows.

mod matching;
mod names;
mod skeleton;

pub use matching::{Choice, Gap, MatchError, Matcher, Outcome, Reason, Twists};
pub use skeleton::{Bone, Rest, Skeleton, SkeletonError};
