// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Retarget model-space motion from an animated target to an aligned source.
//! Adapted from Overtone 12ae671bf, overtone-drive/src/drive.rs and
//! overtone-borrow/src/lib.rs. Compile once per correspondence revision.

use crate::{Skeleton, skeleton::Subtrees};
pub use contour_math::Affine;
use contour_math::{
    NO_TURN, Quat, Vec3, add, between, column, conjugate, cross, dot, from_matrix, mat_vec, mul,
    norm, scale, slerp, sub, swing, to_matrix, twist, unit,
};
use std::fmt;
mod bind;
mod contact;
mod lean;
mod reach;
mod rest;
pub use bind::{bindings, follow, limbs};
pub use contact::{ContactPlan, ContactReport};
pub use lean::Span;
use reach::Goal;
pub use reach::{Limb, ReachSpace, ReachStatus};
pub use rest::{Alignment, Fit, align};

/// A failed rig, binding or frame check. Indices always refer to original rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Wrong number of joint rows or contact goals.
    Length,
    /// Invalid source index.
    Source(usize),
    /// Invalid target index.
    Target(usize),
    /// Source row without a required rest head.
    SourceHead(usize),
    /// Target row without a required rest head.
    TargetHead(usize),
    /// Incompatible binding, axis or share at this source row.
    Binding(usize),
    /// Invalid contact settings or incompatible plan.
    Contacts,
    /// Invalid, duplicate or disconnected source contact joint.
    Contact(usize),
    /// A target driver on a contact path was missing.
    MissingDriver(usize),
    /// Invalid or overlapping reach at this index in the limb list.
    Limb(usize),
    /// Nonfinite transform or unsupported scale, shear or reflection.
    Frame(usize),
    /// Invalid derived coordinates or transform at a source row.
    Geometry(usize),
    /// Two source joints compete for a unique fitting landmark.
    Landmark(usize, usize),
    /// Two or more equally near structural descendants of this helper.
    AmbiguousHelper(usize),
    /// Missing or invalid shared mass for this pair of source rows.
    Shared(usize, usize),
    /// Incomplete, conflicting or unresolved chain proposal at this source root.
    Chain(usize),
    /// Invalid minimum displacement for hanging strands.
    InvalidLimit,
    /// Reach tolerance must be a finite fraction in `[0, 1]`.
    ReachTolerance,
    /// Invalid group of target spans.
    Guide(usize),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length => f.write_str("unexpected number of joint rows or contact goals"),
            Self::Source(i) => write!(f, "invalid source joint {i}"),
            Self::Target(i) => write!(f, "invalid target joint {i}"),
            Self::SourceHead(i) => write!(f, "missing rest head on source joint {i}"),
            Self::TargetHead(i) => write!(f, "missing rest head on target joint {i}"),
            Self::Binding(i) => write!(f, "invalid driver for source joint {i}"),
            Self::Contacts => f.write_str("expected positive contact settings and an FK plan"),
            Self::Contact(i) => write!(f, "invalid source contact joint {i}"),
            Self::MissingDriver(i) => write!(f, "missing target contact driver {i}"),
            Self::Limb(i) => write!(f, "invalid or overlapping reach at limb {i}"),
            Self::Frame(i) => write!(
                f,
                "target joint {i} needs a finite rotation with positive uniform scale and finite translation"
            ),
            Self::Geometry(i) => write!(f, "invalid derived geometry at source joint {i}"),
            Self::Landmark(a, b) => write!(f, "source joints {a} and {b} compete for one landmark"),
            Self::AmbiguousHelper(i) => write!(f, "multiple equally near matches below helper {i}"),
            Self::Shared(a, b) => write!(
                f,
                "missing or invalid shared mass for source joints {a} and {b}"
            ),
            Self::Chain(i) => write!(f, "unresolved or conflicting proposal at source root {i}"),
            Self::InvalidLimit => {
                f.write_str("hanging displacement must be finite and nonnegative")
            }
            Self::ReachTolerance => f.write_str("expected a reach tolerance in [0, 1]"),
            Self::Guide(i) => write!(f, "invalid spans in guide {i}"),
        }
    }
}
impl std::error::Error for Error {}

/// One explicit instruction per source joint. Use structural matches here,
/// keeping inherited intake links as riders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Binding {
    /// Follow the nearest available parent motion. An unbound root stays put.
    #[default]
    Ride,
    /// Take this target's absolute turn from rest.
    Match(usize),
    /// Share the lower joint's turn with the parent.
    Helper {
        /// Matched source descendant.
        below: usize,
        /// Interpolation fraction from parent to lower turn, inclusive `[0, 1]`.
        share: f64,
    },
    /// Take only axial roll, distributed by projected position along the limb.
    Twist {
        /// Matched source descendant.
        below: usize,
    },
    /// Follow a relative bend, removing roll around the target rest axis.
    Chain {
        /// Animated target joint.
        target: usize,
        /// Target row mapped from the previous source joint.
        reference: usize,
        /// Target joint's longitudinal direction in rest space.
        axis: Vec3,
    },
    /// Preserve the rest lean, following only the parent's heading.
    Hang {
        /// Fixed down direction in shared model space.
        down: Vec3,
    },
    /// Follow heading plus a fraction of a weighted target direction.
    /// Consecutive rows using the same guide share a single reference turn.
    Lean {
        /// Index into the span groups supplied to [Plan::with_guides].
        guide: usize,
        /// Absolute fraction along the chain, in `[0, 1]`.
        along: f64,
        /// Fixed down direction in shared model space.
        down: Vec3,
    },
}

/// A compiled, immutable plan. All hierarchy work and twist projections
/// happen here, outside the per-frame loop.
#[derive(Debug)]
pub struct Plan {
    order: Vec<usize>,
    reach_tolerance: f64,
    parent: Vec<Option<usize>>,
    carrier: Vec<Option<usize>>,
    joint: Vec<Vec3>,
    drivers: Vec<Driver>,
    goals: Vec<Goal>,
    targets: usize,
    required: Vec<usize>,
    guides: Vec<Vec<lean::Segment>>,
    lean_count: usize,
}

#[derive(Clone, Copy, Debug)]
enum Driver {
    Ride,
    Match(usize),
    Between(usize, f64, Option<Vec3>),
    Chain(usize, usize, Vec3),
    Hang(Vec3),
    Lean(lean::Lean),
}

fn matched(b: Binding) -> Option<usize> {
    if let Binding::Match(t) = b {
        Some(t)
    } else {
        None
    }
}

fn target_head(rig: &Skeleton, i: usize) -> Result<Vec3, Error> {
    rig.bones()
        .get(i)
        .ok_or(Error::Target(i))?
        .rest
        .map(|r| r.head)
        .ok_or(Error::TargetHead(i))
}

fn heads(rig: &Skeleton) -> Result<Vec<Vec3>, Error> {
    rig.bones()
        .iter()
        .enumerate()
        .map(|(i, b)| b.rest.map(|r| r.head).ok_or(Error::SourceHead(i)))
        .collect()
}

// Closest *matched* ancestor for a matched joint, skipping intermediate
// helpers. Ordinary joints follow the actual parent.
fn ancestors(source: &Skeleton, links: &[Option<usize>]) -> Vec<Option<usize>> {
    let mut above = vec![None; links.len()];
    for &i in &source.parent_first {
        above[i] = source.bones()[i].parent.and_then(|p| {
            if links[p].is_some() {
                Some(p)
            } else {
                above[p]
            }
        });
    }
    above
}

enum Correction<'a> {
    None,
    Reach(Limb, Quat, Quat),
    Contacts(&'a [Option<usize>]),
}

impl Plan {
    /// Compile validated bindings for aligned source rest heads. Limb indices
    /// are source rows. An empty limb list disables positional IK.
    pub fn new(
        source: &Skeleton,
        target: &Skeleton,
        bindings: &[Binding],
        limbs: &[Limb],
    ) -> Result<Self, Error> {
        Self::with_guides(source, target, bindings, limbs, &[])
    }

    /// Compile with ordered groups of target spans for [Binding::Lean].
    /// The caller supplies skeletal endpoints and positive weights only.
    pub fn with_guides(
        source: &Skeleton,
        target: &Skeleton,
        bindings: &[Binding],
        limbs: &[Limb],
        guides: &[Vec<Span>],
    ) -> Result<Self, Error> {
        let n = source.bones().len();
        if bindings.len() != n {
            return Err(Error::Length);
        }
        let targets = target.bones().len();
        let check = |t| {
            if t < targets {
                Ok(t)
            } else {
                Err(Error::Target(t))
            }
        };
        let links: Vec<_> = bindings.iter().copied().map(matched).collect();
        let above = ancestors(source, &links);
        let parent: Vec<_> = source.bones().iter().map(|b| b.parent).collect();
        let mut carrier = parent.clone();
        let rest = heads(source)?;
        let mut joint = rest.clone();
        let mut drivers = vec![Driver::Ride; n];
        let mut projected = vec![0.; n];
        let guides = lean::compile(target, guides)?;
        let mut lean_count = 0;

        // Verify each helper actually lies on the path to its indicated
        // lower match. A parent-first order need not be a DFS interval.
        let intervals = std::cell::OnceCell::new();
        for &i in &source.parent_first {
            let invalid = Error::Binding(i);
            let dir = |v| unit(v).ok_or(invalid);
            drivers[i] = match bindings[i] {
                Binding::Match(t) => {
                    carrier[i] = above[i].or(parent[i]);
                    Driver::Match(check(t)?)
                }
                Binding::Ride => Driver::Ride,
                Binding::Hang { down } if parent[i].is_some() => Driver::Hang(dir(down)?),
                Binding::Lean { guide, along, down }
                    if guide < guides.len() && (0.0..=1.0).contains(&along) =>
                {
                    let p = parent[i].ok_or(invalid)?;
                    let down = dir(down)?;
                    let (slot, first) = match drivers[p] {
                        Driver::Lean(up) if up.guide == guide => {
                            if up.down != down {
                                return Err(invalid);
                            }
                            (up.slot, false)
                        }
                        _ => {
                            lean_count += 1;
                            (lean_count - 1, true)
                        }
                    };
                    Driver::Lean(lean::Lean {
                        guide,
                        along,
                        down,
                        slot,
                        first,
                    })
                }
                Binding::Chain {
                    target: t,
                    reference,
                    axis,
                } if parent[i].is_some() => Driver::Chain(check(t)?, check(reference)?, dir(axis)?),
                Binding::Helper { below, .. } | Binding::Twist { below } => {
                    let tree = intervals.get_or_init(|| Subtrees::new(source));
                    let a = above[i].ok_or(invalid)?;
                    let t = links
                        .get(below)
                        .ok_or(Error::Source(below))?
                        .ok_or(invalid)?;
                    if above[below] != Some(a) || !tree.contains(i, below) {
                        return Err(invalid);
                    }
                    if let Binding::Helper { share, .. } = bindings[i] {
                        if !(0.0..=1.0).contains(&share) {
                            return Err(invalid);
                        }
                        Driver::Between(t, share, None)
                    } else {
                        let limb = sub(rest[below], rest[a]);
                        let axis = dir(limb)?;
                        let along = (dot(sub(rest[i], rest[a]), axis) / norm(limb)).clamp(0., 1.);
                        let before = parent[i]
                            .filter(|&p| bindings[p] == bindings[i])
                            .map_or(0., |p| projected[p]);
                        if !along.is_finite() || along < before {
                            return Err(invalid);
                        }
                        projected[i] = along;
                        joint[i] = add(rest[a], scale(limb, along));
                        if !joint[i].iter().all(|v| v.is_finite()) {
                            return Err(Error::Geometry(i));
                        }
                        let share = if before < 1. {
                            (along - before) / (1. - before)
                        } else {
                            0.
                        };
                        Driver::Between(t, share, Some(axis))
                    }
                }
                _ => return Err(invalid),
            };
        }
        let goals = reach::compile(source, target, limbs, &links, &above)?;
        // A small accessory can be driven by a handful of rows of a large
        // rig. Read each referenced target once, including chain references.
        let mut used = vec![false; targets];
        for &driver in &drivers {
            match driver {
                Driver::Match(t) | Driver::Between(t, ..) => used[t] = true,
                Driver::Chain(t, r, _) => {
                    used[t] = true;
                    used[r] = true;
                }
                Driver::Lean(lean) if lean.first => {
                    for segment in &guides[lean.guide] {
                        used[segment.span.first] = true;
                        used[segment.span.last] = true;
                    }
                }
                Driver::Ride | Driver::Hang(_) | Driver::Lean(_) => (),
            }
        }
        let required = used
            .iter()
            .enumerate()
            .filter_map(|(i, &read)| read.then_some(i))
            .collect();
        Ok(Self {
            order: source.parent_first.clone(),
            reach_tolerance: 0.,
            parent,
            carrier,
            joint,
            drivers,
            goals,
            targets,
            required,
            guides,
            lean_count,
        })
    }

    /// Choose how to transfer one limb, indexed in the original limb list.
    /// For example use relative arm motion and absolute planted feet.
    pub fn with_reach_space(mut self, limb: usize, space: ReachSpace) -> Result<Self, Error> {
        let goal = self.goals.get_mut(limb).ok_or(Error::Limb(limb))?;
        if space == ReachSpace::Relative && goal.origin.is_none() {
            return Err(Error::TargetHead(goal.root));
        }
        goal.space = space;
        Ok(self)
    }

    /// Preserve the first pose when both the middle and end are within
    /// this fraction of the full limb length of their targets. Defaults
    /// to zero. Useful for noisy single-precision input near extension.
    /// Reach status still describes the requested distance.
    pub fn with_reach_tolerance(mut self, fraction: f64) -> Result<Self, Error> {
        if !(0.0..=1.0).contains(&fraction) {
            return Err(Error::ReachTolerance);
        }
        self.reach_tolerance = fraction;
        Ok(self)
    }

    /// Aligned pivots after twist projection, in original source order.
    pub fn pivots(&self) -> &[Vec3] {
        &self.joint
    }

    /// Evaluate a single frame with a temporary workspace.
    pub fn pose(&self, now: &[Option<Affine>]) -> Result<Vec<Affine>, Error> {
        let mut work = Workspace::default();
        self.pose_into(now, &mut work)?;
        Ok(work.out)
    }

    /// One absolute rest-to-now delta per target, in shared model space.
    /// Missing rows use parent motion. Output maps aligned source rest to now.
    /// Only referenced target rows are read and validated.
    /// No allocations after warming a workspace of sufficient capacity.
    pub fn pose_into<'w>(
        &self,
        now: &[Option<Affine>],
        work: &'w mut Workspace,
    ) -> Result<&'w [Affine], Error> {
        work.evaluate(|work| {
            self.prepare(now, work)?;
            self.pass(&self.order, now, work, Correction::None)?;
            // Compilation rejects overlapping subtrees, so each correction
            // can be applied immediately without touching any other goal.
            for g in &self.goals {
                let (status, bend) = g.solve(&self.joint, &work.out, now, self.reach_tolerance)?;
                work.status.push(status);
                if let Some((a, b)) = bend {
                    self.pass(&g.subtree, now, work, Correction::Reach(g.limb, a, b))?;
                }
            }
            Ok(())
        })
    }

    fn prepare(&self, now: &[Option<Affine>], work: &mut Workspace) -> Result<(), Error> {
        if now.len() != self.targets {
            return Err(Error::Length);
        }
        work.input.resize(self.targets, None);
        for &i in &self.required {
            work.input[i] = now[i]
                .map(|m| Motion::read(m).ok_or(Error::Frame(i)))
                .transpose()?;
        }
        let n = self.order.len();
        work.out.resize(n, Affine::IDENTITY);
        work.motion.resize(n, Motion::default());
        work.leans.resize(self.lean_count, (NO_TURN, NO_TURN));
        Ok(())
    }

    fn pass(
        &self,
        order: &[usize],
        now: &[Option<Affine>],
        w: &mut Workspace,
        correction: Correction<'_>,
    ) -> Result<(), Error> {
        for &i in order {
            let p = self.parent[i];
            let up = p.map(|p| w.motion[p]).unwrap_or_default();
            let turn = match self.drivers[i] {
                Driver::Ride => None,
                Driver::Match(t) => w.input[t].map(|m| m.q),
                Driver::Hang(down) => Some(lean::heading(up.q, down)),
                Driver::Lean(rule) => {
                    if rule.first {
                        w.leans[rule.slot] = rule
                            .measure(up.q, &self.guides[rule.guide], now)
                            .ok_or(Error::Geometry(i))?;
                    }
                    let (yaw, bend) = w.leans[rule.slot];
                    Some(mul(slerp(NO_TURN, bend, rule.along), yaw))
                }
                Driver::Chain(t, r, axis) => w.input[t].zip(w.input[r]).map(|(bone, reference)| {
                    mul(up.q, swing(mul(conjugate(reference.q), bone.q), axis))
                }),
                Driver::Between(t, share, axis) => w.input[t].map(|m| match axis {
                    None => slerp(up.q, m.q, share),
                    Some(axis) => mul(
                        up.q,
                        slerp(NO_TURN, twist(mul(conjugate(up.q), m.q), axis), share),
                    ),
                }),
            };
            let Some(mut q) = turn else {
                w.out[i] = p.map_or(Affine::IDENTITY, |p| w.out[p]);
                w.motion[i] = up;
                continue;
            };
            match correction {
                Correction::Reach(limb, root, _) if i == limb.root => q = mul(root, q),
                Correction::Reach(limb, _, middle) if i == limb.middle => q = mul(middle, q),
                Correction::Contacts(slots) => {
                    if let Some(slot) = slots[i] {
                        q = mul(w.contacts.turns[slot], q);
                    }
                }
                _ => {}
            }
            let pivot = self.joint[i];
            let (to, size) = if let Some(c) = self.carrier[i] {
                (w.out[c].apply(pivot), up.size)
            } else if let Driver::Match(t) = self.drivers[i] {
                (now[t].unwrap().apply(pivot), w.input[t].unwrap().size)
            } else {
                unreachable!("only matched roots turn")
            };
            let m = to_matrix(q).map(|row| row.map(|x| x * size));
            let out = Affine::about(m, pivot, to);
            if !finite(out) {
                return Err(Error::Geometry(i));
            }
            w.motion[i] = Motion { q, size };
            w.out[i] = out;
        }
        Ok(())
    }
}

fn finite(a: Affine) -> bool {
    a.t.iter()
        .chain(a.m.iter().flatten())
        .all(|v| v.is_finite())
}

#[derive(Clone, Copy, Debug)]
struct Motion {
    q: Quat,
    size: f64,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            q: NO_TURN,
            size: 1.,
        }
    }
}
impl Motion {
    fn read(a: Affine) -> Option<Self> {
        if !finite(a) {
            return None;
        }
        if a.m == contour_math::IDENTITY3 {
            return Some(Self::default());
        }
        // Evaluated rotations can stretch one axis slightly while shortening
        // another. A single column is a biased estimate of the common scale.
        let columns = [0, 1, 2].map(|i| column(&a.m, i));
        let lengths = columns.map(norm);
        let size = lengths.iter().sum::<f64>() / 3.;
        // Reject nearly collapsed transforms before dividing by their scale.
        const MIN_UNIFORM_SCALE: f64 = 1e-12;
        if !size.is_finite() || size <= MIN_UNIFORM_SCALE {
            return None;
        }
        let [x, y, z] = columns.map(|v| scale(v, 1. / size));
        if dot(cross(x, y), z) <= 0. {
            return None;
        }
        // Screen all axes symmetrically. Only borderline inputs need
        // the nearest proper rotation and a per-column residual check.
        const COLUMN_TOLERANCE: f64 = 1e-5;
        let error = (dot(x, x) - 1.)
            .abs()
            .max((dot(y, y) - 1.).abs())
            .max((dot(z, z) - 1.).abs())
            .max(dot(x, y).abs())
            .max(dot(y, z).abs())
            .max(dot(z, x).abs());
        // A column error of at most t changes each dot product by at
        // most 2t + t². Three times t is a conservative rejection bound.
        if error > 3. * COLUMN_TOLERANCE {
            return None;
        }
        let normalized = contour_math::transpose(&[x, y, z]);
        let q = if error > COLUMN_TOLERANCE {
            let turn = contour_math::nearest(&normalized)?;
            for (i, v) in [x, y, z].into_iter().enumerate() {
                if norm(sub(v, column(&turn, i))) > COLUMN_TOLERANCE {
                    return None;
                }
            }
            from_matrix(&turn)
        } else {
            from_matrix(&normalized)
        };
        Some(Self { q, size })
    }
}

/// Reusable per-stream memory. Keep the plan immutable across threads.
/// Both kinds of plans clear all reports on error and on each new frame.
#[derive(Default, Debug)]
pub struct Workspace {
    input: Vec<Option<Motion>>,
    motion: Vec<Motion>,
    out: Vec<Affine>,
    status: Vec<ReachStatus>,
    contacts: contact::Scratch,
    leans: Vec<(Quat, Quat)>,
}

impl Workspace {
    fn clear_reports(&mut self) {
        self.status.clear();
        self.contacts.reports.clear();
        self.contacts.iterations = 0;
    }

    fn evaluate(
        &mut self,
        frame: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<&[Affine], Error> {
        self.clear_reports();
        if let Err(error) = frame(self) {
            self.clear_reports();
            self.out.clear();
            return Err(error);
        }
        Ok(&self.out)
    }

    /// Borrow the last successful output alongside [Self::contacts] or
    /// [Self::reaches]. Empty before evaluation and after any failed frame.
    pub fn transforms(&self) -> &[Affine] {
        &self.out
    }

    /// One status per requested limb after a successful frame.
    pub fn reaches(&self) -> &[ReachStatus] {
        &self.status
    }
}
