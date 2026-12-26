#![doc = include_str!("../README.md")]

mod matching;
mod names;
mod skeleton;

pub use matching::{Choice, Gap, MatchError, Matcher, Outcome, Reason, Twists};
pub use skeleton::{Bone, Rest, Skeleton, SkeletonError};
