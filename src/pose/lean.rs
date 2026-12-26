// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stateless orientation constraints adapted from overtone-drive/src/drive.rs.

use super::*;

/// A direction measured between two animated target joints. Ordered
/// weights combine turns by progressive spherical interpolation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Target start joint.
    pub first: usize,
    /// Target end joint.
    pub last: usize,
    /// Positive relative weight.
    pub weight: f64,
}

#[derive(Debug)]
pub(super) struct Segment {
    pub span: Span,
    from: Vec3,
    to: Vec3,
}

pub(super) fn compile(target: &Skeleton, groups: &[Vec<Span>]) -> Result<Vec<Vec<Segment>>, Error> {
    groups
        .iter()
        .enumerate()
        .map(|(i, group)| {
            if group.is_empty() {
                return Err(Error::Guide(i));
            }
            let mut total = 0.;
            group
                .iter()
                .map(|&span| {
                    let from = target_head(target, span.first)?;
                    let to = target_head(target, span.last)?;
                    total += span.weight;
                    if !total.is_finite() || span.weight <= 0. || unit(sub(to, from)).is_none() {
                        return Err(Error::Guide(i));
                    }
                    Ok(Segment { span, from, to })
                })
                .collect()
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Lean {
    pub guide: usize,
    pub along: f64,
    pub down: Vec3,
    pub slot: usize,
    pub first: bool,
}

pub(super) fn heading(up: Quat, down: Vec3) -> Quat {
    mul(between(mat_vec(&to_matrix(up), down), down), up)
}

impl Lean {
    pub fn measure(
        self,
        up: Quat,
        guide: &[Segment],
        now: &[Option<Affine>],
    ) -> Option<(Quat, Quat)> {
        let yaw = heading(up, self.down);
        let turn = to_matrix(yaw);
        let (mut lean, mut seen) = (NO_TURN, 0.);
        for &Segment { span, from, to } in guide {
            let (Some(a), Some(b)) = (now[span.first], now[span.last]) else {
                continue;
            };
            let moved = sub(b.apply(to), a.apply(from));
            if !norm(moved).is_finite() {
                return None;
            }
            if unit(moved).is_none() {
                continue;
            }
            let delta = between(mat_vec(&turn, sub(to, from)), moved);
            seen += span.weight;
            lean = slerp(lean, delta, span.weight / seen);
        }
        Some((yaw, lean))
    }
}
