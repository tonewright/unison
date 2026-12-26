#![doc = include_str!("../README.md")]

pub mod chains;
pub mod intake;
mod matching;
mod names;
pub mod pose;
mod skeleton;

pub use matching::{Choice, Gap, MatchError, Matcher, Outcome, Reason, Twists};
pub use skeleton::{Bone, Rest, Skeleton, SkeletonError};
