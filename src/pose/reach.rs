// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Analytic two-link reach adapted from overtone-drive/src/drive.rs.

use super::*;

/// A two-link reach through three consecutive structural matches. Helpers
/// can intervene. The animated middle supplies the preferred bend plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limb {
    /// Source shoulder or hip.
    pub root: usize,
    /// Source elbow or knee.
    pub middle: usize,
    /// Source wrist or ankle.
    pub end: usize,
}

/// Interpretation of a two-link reach request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReachSpace {
    /// Reach the animated target position in common model coordinates.
    #[default]
    Absolute,
    /// Transfer the root-to-end direction and fraction of full extension.
    Relative,
}

/// Outcome of an optional positional constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReachStatus {
    /// The goal is reachable.
    Reached,
    /// The nearest reachable distance was used.
    Clamped,
    /// One of the three target transforms is missing.
    Missing,
    /// The limb has no length, direction or identifiable bend plane.
    Degenerate,
}

#[derive(Debug)]
pub(super) struct Goal {
    pub limb: Limb,
    pub subtree: Vec<usize>,
    pub(super) space: ReachSpace,
    pub(super) origin: Option<Vec3>,
    pub(super) root: usize,
    bend: usize,
    end: usize,
    pole: Vec3,
    goal: Vec3,
}

pub(super) fn compile(
    source: &Skeleton,
    target: &Skeleton,
    limbs: &[Limb],
    links: &[Option<usize>],
    above: &[Option<usize>],
) -> Result<Vec<Goal>, Error> {
    if limbs.is_empty() {
        return Ok(Vec::new());
    }
    let mut goals = Vec::with_capacity(limbs.len());
    let mut affected = vec![None; links.len()];
    for (i, &limb) in limbs.iter().enumerate() {
        let get = |j: usize| links.get(j).copied().flatten().ok_or(Error::Limb(i));
        let root = get(limb.root)?;
        let bend = get(limb.middle)?;
        let end = get(limb.end)?;
        if above[limb.middle] != Some(limb.root)
            || above[limb.end] != Some(limb.middle)
            || affected[limb.root].replace(i).is_some()
        {
            return Err(Error::Limb(i));
        }
        goals.push(Goal {
            limb,
            subtree: Vec::new(),
            space: ReachSpace::Absolute,
            origin: target.bones()[root].rest.map(|r| r.head),
            root,
            bend,
            end,
            pole: target_head(target, bend)?,
            goal: target_head(target, end)?,
        });
    }
    for &i in &source.parent_first {
        if let Some(previous) = source.bones()[i].parent.and_then(|p| affected[p]) {
            if let Some(index) = affected[i] {
                return Err(Error::Limb(index));
            }
            affected[i] = Some(previous);
        }
        if let Some(index) = affected[i] {
            goals[index].subtree.push(i);
        }
    }
    Ok(goals)
}

// Treat collapsed links as degenerate before solving the triangle.
const MIN_LINK_LENGTH_M: f64 = 1e-12;

type Solution = (ReachStatus, Option<(Quat, Quat)>);

impl Goal {
    pub(super) fn solve(
        &self,
        joints: &[Vec3],
        first: &[Affine],
        now: &[Option<Affine>],
        tolerance: f64,
    ) -> Result<Solution, Error> {
        use ReachStatus::*;
        let (Some(r), Some(b), Some(e)) = (now[self.root], now[self.bend], now[self.end]) else {
            return Ok((Missing, None));
        };
        let mut goal = e.apply(self.goal);
        let mut pole = b.apply(self.pole);
        let at = |i: usize| first[i].apply(joints[i]);
        let origin = at(self.limb.root);
        let mid = at(self.limb.middle);
        let tip = at(self.limb.end);
        let a = sub(mid, origin);
        let b = sub(tip, mid);
        let (upper, lower) = (norm(a), norm(b));
        let max = upper + lower;
        if self.space == ReachSpace::Relative {
            let from = r.apply(self.origin.ok_or(Error::TargetHead(self.root))?);
            let first = norm(sub(pole, from));
            let second = norm(sub(goal, pole));
            if !(first + second).is_finite() {
                return Err(Error::Geometry(self.limb.root));
            }
            if first.min(second) <= MIN_LINK_LENGTH_M {
                return Ok((Degenerate, None));
            }
            let ratio = max / (first + second);
            goal = add(origin, scale(sub(goal, from), ratio));
            pole = add(origin, scale(sub(pole, from), ratio));
        }
        let toward = sub(goal, origin);
        let d = norm(toward);
        if ![upper, lower, d, norm(sub(pole, origin))]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(Error::Geometry(self.limb.root));
        }
        let Some(axis) = unit(toward) else {
            return Ok((Degenerate, None));
        };
        if upper.min(lower) <= MIN_LINK_LENGTH_M {
            return Ok((Degenerate, None));
        }
        let min = (upper - lower).abs();
        let reach = d.clamp(min, max);
        let status = if d == reach { Reached } else { Clamped };
        // Near a straight limb, tiny positional noise can become a much
        // larger bend. Preserve FK only if the pole agrees as well.
        let limit = tolerance * max;
        if norm(sub(tip, goal)) <= limit && norm(sub(mid, pole)) <= limit {
            return Ok((status, None));
        }
        // At either limit the pole is irrelevant. Do not bend a straight
        // limb by adding an arbitrary epsilon to the requested distance.
        let desired = if reach == max {
            scale(axis, upper)
        } else if reach == min {
            scale(axis, upper.copysign(upper - lower))
        } else {
            let side = |v| unit(sub(v, scale(axis, dot(v, axis))));
            let Some(out) = side(sub(pole, origin)).or_else(|| side(a)) else {
                return Ok((Degenerate, None));
            };
            let cos = ((upper * upper + reach * reach - lower * lower) / (2. * upper * reach))
                .clamp(-1., 1.);
            scale(
                add(scale(axis, cos), scale(out, (1. - cos * cos).sqrt())),
                upper,
            )
        };
        let root = between(a, desired);
        let lower = between(
            mat_vec(&to_matrix(root), b),
            sub(scale(axis, reach), desired),
        );
        Ok((status, Some((root, mul(lower, root)))))
    }
}
