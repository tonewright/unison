// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adapted from Overtone f1d095b11 overtone-borrow/src/paired.rs
//! Taken::outrun and chains.rs. Thresholds and landmarks come from callers.

use super::*;
use crate::chains::{Kind, Shape};
use std::collections::HashMap;

/// Host policy for one attachment region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReachRules {
    /// Maximum source run as a multiple of the matched target run.
    pub max_ratio: f64,
    /// Minimum length of the offset from root to mean head, in metres.
    pub min_displacement: f64,
    /// Body landmark height for unmatched strands, in metres.
    pub boundary: Option<f64>,
    /// Regional fallback only for descending unknown groups with no target
    /// strands. Leave absent when the region supplies no evidence.
    pub fallback: Option<Kind>,
}

/// Measurements for a free source group, independent of final row matches.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    /// Source root.
    pub root: usize,
    /// Supporting body region.
    pub region: usize,
    /// Declared or inferred kind before consulting a regional fallback.
    pub kind: Option<Kind>,
    /// Source shape or reason it cannot be measured.
    pub shape: Result<Shape, Review>,
    /// Chosen swing root and run, absent for cloth and unmatched groups.
    pub target: Result<Option<(usize, f64)>, Review>,
}

/// Analysis only. The caller decides which groups to keep or split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assessment {
    /// Did not qualify as hair or skirt.
    Unclassified,
    /// Cloth uses per-joint proximity.
    Cloth,
    /// Matched run strictly exceeds the allowed ratio.
    Long(Kind),
    /// Unmatched hanging strand drops strictly below the region boundary.
    Below(Kind),
    /// No cutoff was crossed.
    Within(Kind),
    /// An unmatched hanging strand needs a body landmark.
    MissingBoundary(Kind),
    /// A tie or missing geometry prevents assessment.
    Review(Review),
}

impl Reach {
    /// Assess a group without recomputing its shape. Reject invalid policy
    /// values and preserve ambiguous targets for review.
    pub fn assess(&self, rules: ReachRules) -> Result<Assessment, ChainError> {
        if !rules.max_ratio.is_finite()
            || rules.max_ratio < 0.
            || !rules.min_displacement.is_finite()
            || rules.min_displacement < 0.
            || rules.boundary.is_some_and(|z| !z.is_finite())
        {
            return Err(ChainError::Limits);
        }
        let target = match &self.target {
            Err(Review::NearBody | Review::NotHanging) => return Ok(Assessment::Unclassified),
            Err(e) => return Ok(Assessment::Review(e.clone())),
            Ok(t) => *t,
        };
        let Some(kind) = self.kind.or(rules.fallback) else {
            return Ok(Assessment::Unclassified);
        };
        if kind == Kind::Cloth {
            return Ok(Assessment::Cloth);
        }
        let shape = match &self.shape {
            Err(e) => return Ok(Assessment::Review(e.clone())),
            Ok(s) => s,
        };
        if let Some((_, run)) = target {
            if shape.run > rules.max_ratio * run {
                return Ok(Assessment::Long(kind));
            }
        } else if shape.offset[2] < 0. && shape.displacement > rules.min_displacement {
            let Some(z) = rules.boundary else {
                return Ok(Assessment::MissingBoundary(kind));
            };
            if shape.lowest < z {
                return Ok(Assessment::Below(kind));
            }
        }
        Ok(Assessment::Within(kind))
    }
}

pub(super) fn measure(
    source: &Chains<'_>,
    target: &Chains<'_>,
    proposals: &[Proposal],
) -> Vec<Reach> {
    if proposals.is_empty() {
        return Vec::new();
    }
    // A long target can carry many sources. Measure each selected run once.
    let mut runs = HashMap::new();
    for p in proposals {
        if let Ok(Mapping::Swing { root, .. }) = p.mapping {
            runs.insert(root, Err(Review::NoTarget));
        }
    }
    for g in target.groups() {
        if let Some(run) = runs.get_mut(&g.root) {
            *run = target.run(g);
        }
    }
    source
        .groups()
        .iter()
        .filter(|g| g.status == Status::Free)
        .zip(proposals)
        .map(|(g, p)| {
            let target = match &p.mapping {
                Ok(Mapping::Swing { root, .. }) => runs[root].clone().map(|d| Some((*root, d))),
                Ok(Mapping::Cloth(_)) | Err(Review::NoTarget) => Ok(None),
                Err(e) => Err(e.clone()),
            };
            Reach {
                root: g.root,
                region: g.region.expect("free group has an anchor"),
                kind: p.kind,
                shape: source.shape(g),
                target,
            }
        })
        .collect()
}
