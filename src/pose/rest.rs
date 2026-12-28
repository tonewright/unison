// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rest solves adapted from Overtone 12ae671bf, overtone-borrow/src/rest.rs
//! and the skeletal part of onto.rs. No mesh, face or footwear inputs.

use super::*;
use crate::names;
use contour_math::{IDENTITY3, Mat3, fitted, mat_mul};
use std::collections::HashMap;

// Nearly coincident rest heads give an unstable direction for fitting a turn.
const MIN_DIRECTION_LENGTH_M: f64 = 1e-5;

/// How to place a source in the target rest pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Turn segments around carried pivots without changing lengths.
    Preserve,
    /// Also fit one uniform scale from matched heights above the floor.
    Height,
    /// Start with the height fit and reach the target's humanoid joints
    /// along each limb, without stretching transverse directions.
    Target,
}

/// Rest-space placement, independent of the animation stream.
#[derive(Debug)]
pub struct Alignment {
    /// New skeleton with stable source indices and aligned absolute bases.
    pub rig: Skeleton,
    /// Original source rest to aligned rest, one affine per joint.
    pub transforms: Vec<Affine>,
    /// Global height factor before any axial corrections.
    pub scale: f64,
}

struct Rig<'a> {
    source: &'a Skeleton,
    names: Vec<String>,
    points: Vec<Vec3>,
    dest: Vec<Option<Vec3>>,
    above: Vec<Option<usize>>,
    below: Vec<Vec<usize>>,
    hips: Option<usize>,
}

/// Fit only structural matches. Unmatched rows follow a fitted ancestor.
/// Local axes, when supplied, are transformed alongside heads. Pass
/// the resulting rig to [Plan::new] with the same bindings.
pub fn align(
    source: &Skeleton,
    target: &Skeleton,
    bindings: &[Binding],
    fit: Fit,
) -> Result<Alignment, Error> {
    if bindings.len() != source.bones().len() {
        return Err(Error::Length);
    }
    let links: Vec<_> = bindings.iter().copied().map(matched).collect();
    let above = ancestors(source, &links);
    let mut below = vec![Vec::new(); links.len()];
    let mut dest = vec![None; links.len()];
    let mut hips = None;
    let mut roots = Vec::new();
    for (i, &link) in links.iter().enumerate() {
        let Some(t) = link else { continue };
        dest[i] = Some(target_head(target, t)?);
        if let Some(p) = above[i] {
            below[p].push(i);
        }
        let word = target.pose_word(t);
        if word == "hips"
            && let Some(other) = hips.replace(i)
        {
            return Err(Error::Landmark(other, i));
        }
        if matches!(
            word.as_str(),
            "upper arm.L" | "upper arm.R" | "thigh.L" | "thigh.R"
        ) {
            roots.push(i);
        }
    }
    let names = (0..source.bones().len())
        .map(|i| source.pose_word(i))
        .collect();
    let mut rig = Rig {
        source,
        names,
        points: heads(source)?,
        dest,
        above,
        below,
        hips,
    };
    let whole = if fit == Fit::Preserve {
        Affine::IDENTITY
    } else {
        rig.height(&roots)?
    };
    for p in &mut rig.points {
        *p = whole.apply(*p);
    }
    let mut transforms = rig.turns()?;
    for (i, t) in transforms.iter_mut().enumerate() {
        rig.points[i] = t.apply(rig.points[i]);
        *t = t.then_after(&whole);
        if !finite(*t) || !rig.points[i].iter().all(|v| v.is_finite()) {
            return Err(Error::Geometry(i));
        }
    }
    if fit == Fit::Target {
        let axial = rig.axial(bindings)?;
        for (t, a) in transforms.iter_mut().zip(axial) {
            *t = a.then_after(t);
        }
    }
    let mut bones = source.bones().to_vec();
    for (i, (b, t)) in bones.iter_mut().zip(&transforms).enumerate() {
        let r = b.rest.as_mut().expect("heads checked");
        r.head = t.apply(r.head);
        r.basis = r.basis.map(|m| mat_mul(&t.m, &m));
        if !finite(*t)
            || !r
                .head
                .iter()
                .chain(r.basis.iter().flatten().flatten())
                .all(|v| v.is_finite())
        {
            return Err(Error::Geometry(i));
        }
    }
    Ok(Alignment {
        rig: source
            .rebuilt(bones)
            .expect("unchanged forest and finite rest"),
        transforms,
        scale: whole.m[0][0],
    })
}

fn spine(name: &str) -> bool {
    matches!(name.split(' ').next(), Some("spine" | "neck"))
}
fn midpoint(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i].midpoint(b[i]))
}

impl Rig<'_> {
    fn height(&self, roots: &[usize]) -> Result<Affine, Error> {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        let mut floor = f64::INFINITY;
        for (p, t) in self.points.iter().zip(&self.dest) {
            if let Some(q) = t {
                low = low.min(p[2]);
                high = high.max(p[2]);
                floor = floor.min(q[2]);
            }
        }
        if high <= low {
            return Ok(Affine::IDENTITY);
        }
        let mut ss = 0.;
        let mut st = 0.;
        let mut sample = |i: usize| -> Result<(), Error> {
            let h = self.points[i][2] - low;
            let k = self.dest[i].unwrap()[2] - floor;
            ss += h * h;
            st += h * k;
            if !ss.is_finite() || !st.is_finite() {
                return Err(Error::Geometry(i));
            }
            Ok(())
        };
        if roots.is_empty() {
            // Without shoulder or hip anchors, omit the lowest quarter of
            // the matched span so near-floor points do not drive the fit.
            let cutoff = 0.25 * (high - low);
            for (i, p) in self.points.iter().enumerate() {
                if self.dest[i].is_some() && p[2] - low > cutoff {
                    sample(i)?;
                }
            }
        } else {
            for &i in roots {
                sample(i)?;
            }
        }
        // A flat or incomplete target supplies no evidence for a scale.
        if ss == 0. || st == 0. {
            return Ok(Affine::IDENTITY);
        }
        let [x, y, _] = self.hips.map_or([0.; 3], |i| self.points[i]);
        Ok(Affine::scaled(st / ss, [x, y, low]))
    }

    fn turns(&self) -> Result<Vec<Affine>, Error> {
        let mut out = vec![Affine::IDENTITY; self.points.len()];
        let mut given = Vec::new();
        let mut aimed = Vec::new();
        for &i in &self.source.parent_first {
            let up = self.above[i];
            let inherited = up.map_or(Affine::IDENTITY, |p| out[p]);
            let Some(to) = self.dest[i] else {
                out[i] = inherited;
                continue;
            };
            let name = &self.names[i];
            if let Some(p) = up
                && ((spine(name) && spine(&self.names[p]))
                    || name.starts_with("neck")
                    || name.starts_with("clavicle"))
            {
                out[i] = inherited;
                continue;
            }
            let mut children = &self.below[i];
            if spine(name) {
                while let [c] = children.as_slice() {
                    if !spine(&self.names[*c]) {
                        break;
                    }
                    children = &self.below[*c];
                }
            }
            let mut from = self.points[i];
            let mut at = up.map_or(to, |_| inherited.apply(from));
            let mut turn = inherited.m;
            given.clear();
            aimed.clear();
            for &j in children {
                let a = sub(self.points[j], from);
                let b = sub(self.dest[j].unwrap(), to);
                let (u, v) = (norm(a), norm(b));
                if !u.is_finite() || !v.is_finite() {
                    return Err(Error::Geometry(j));
                }
                if u > MIN_DIRECTION_LENGTH_M && v > MIN_DIRECTION_LENGTH_M {
                    given.push(a);
                    aimed.push(b);
                }
            }
            if given.len() == 1 {
                let correction = to_matrix(between(mat_vec(&turn, given[0]), aimed[0]));
                turn = mat_mul(&correction, &turn);
            } else if given.len() > 1 {
                if let Some((l, r)) = self.pair(children) {
                    let (a, b) = (self.points[l], self.points[r]);
                    let (x, y) = (self.dest[l].unwrap(), self.dest[r].unwrap());
                    turn = to_matrix(between(sub(b, a), sub(y, x)));
                    if up.is_none() {
                        from = midpoint(a, b);
                        at = midpoint(x, y);
                    }
                } else {
                    turn = fitted(&given, &aimed).unwrap_or(turn);
                    if up.is_none() {
                        let k = 1. / (1 + children.len()) as f64;
                        from = scale(
                            children.iter().fold(from, |p, &j| add(p, self.points[j])),
                            k,
                        );
                        at = scale(
                            children
                                .iter()
                                .fold(to, |p, &j| add(p, self.dest[j].unwrap())),
                            k,
                        );
                    }
                }
            }
            out[i] = Affine::about(turn, from, at);
        }
        if let Some(h) = self.hips {
            for i in 0..out.len() {
                if self.dest[i].is_none() && self.above[i].is_none() {
                    out[i] = out[h];
                }
            }
        }
        Ok(out)
    }

    // Only a unique bilateral pair can determine the turn on its own.
    fn pair(&self, children: &[usize]) -> Option<(usize, usize)> {
        let mut pairs = HashMap::<_, [Option<usize>; 2]>::new();
        for &j in children {
            let (base, side) = names::sided(&self.names[j]);
            if side.is_empty() {
                continue;
            }
            if pairs.entry(base).or_default()[(side == ".R") as usize]
                .replace(j)
                .is_some()
            {
                return None;
            }
        }
        let mut valid = pairs
            .values()
            .filter_map(|&[a, b]| a.zip(b))
            .filter(|&(l, r)| {
                norm(sub(self.points[l], self.points[r])) > MIN_DIRECTION_LENGTH_M
                    && norm(sub(self.dest[l].unwrap(), self.dest[r].unwrap()))
                        > MIN_DIRECTION_LENGTH_M
            });
        let pair = valid.next()?;
        valid.next().is_none().then_some(pair)
    }
}

// Align a segment along its own length while keeping width unchanged.
// Use a parent turn for the hand so its inherited roll survives.
fn along(a: Vec3, b: Vec3, up: Mat3) -> Option<(Mat3, Mat3)> {
    let axis = unit(a)?;
    unit(b)?;
    let rotation = mat_mul(&to_matrix(between(mat_vec(&up, a), b)), &up);
    let factor = norm(b) / norm(a);
    let axial = std::array::from_fn(|r| {
        std::array::from_fn(|c| IDENTITY3[r][c] + (factor - 1.) * axis[r] * axis[c])
    });
    Some((rotation, mat_mul(&rotation, &axial)))
}

impl Rig<'_> {
    fn child(&self, i: usize, expected: &str) -> Result<Option<usize>, Error> {
        let children = &self.below[i];
        if let [j] = children.as_slice() {
            return Ok(Some(*j));
        }
        let mut found = None;
        for &j in children {
            let (base, side) = names::sided(&self.names[j]);
            if base == expected
                && side == names::sided(&self.names[i]).1
                && let Some(other) = found.replace(j)
            {
                return Err(Error::Landmark(other, j));
            }
        }
        Ok(found)
    }

    fn axial(&self, bindings: &[Binding]) -> Result<Vec<Affine>, Error> {
        let mut neck = None;
        for (i, name) in self.names.iter().enumerate() {
            if name == "neck"
                && self.dest[i].is_some()
                && let Some(other) = neck.replace(i)
            {
                return Err(Error::Landmark(other, i));
            }
        }
        let torso = self.hips.zip(neck).and_then(|(h, k)| {
            let to = self.dest[h]?;
            let (turn, m) = along(
                sub(self.points[k], self.points[h]),
                sub(self.dest[k]?, to),
                IDENTITY3,
            )?;
            Some((turn, Affine::about(m, self.points[h], to)))
        });
        let mut out = vec![Affine::IDENTITY; bindings.len()];
        let mut turns = vec![IDENTITY3; bindings.len()];
        let mut riding = vec![false; bindings.len()];
        for &i in &self.source.parent_first {
            let at = self.points[i];
            let parent = self.source.bones()[i].parent;
            let up = self.above[i].or(parent).map_or(IDENTITY3, |p| turns[p]);
            let (base, _) = names::sided(&self.names[i]);
            let fit = if let Some(mut to) = self.dest[i] {
                match base {
                    "hips" | "chest" | "neck" => {
                        Some(torso.unwrap_or((IDENTITY3, Affine::about(IDENTITY3, at, to))))
                    }
                    _ if base.starts_with("spine") => {
                        Some(torso.unwrap_or((IDENTITY3, Affine::about(IDENTITY3, at, to))))
                    }
                    "foot" => Some((up, Affine::about(up, at, to))),
                    "head" => Some((IDENTITY3, Affine::about(IDENTITY3, at, to))),
                    "upper arm" | "forearm" | "thigh" | "calf" | "hand" | "clavicle" => {
                        let next = match base {
                            "upper arm" => "forearm",
                            "forearm" => "hand",
                            "thigh" => "calf",
                            "calf" => "foot",
                            "hand" => "middle 1",
                            _ => "upper arm",
                        };
                        if base == "clavicle"
                            && let Some((_, t)) = torso
                        {
                            to = t.apply(at);
                        }
                        let prior = if base == "hand" { up } else { IDENTITY3 };
                        let (turn, m) = self
                            .child(i, next)?
                            .and_then(|j| {
                                along(sub(self.points[j], at), sub(self.dest[j]?, to), prior)
                            })
                            .unwrap_or((prior, prior));
                        Some((turn, Affine::about(m, at, to)))
                    }
                    _ => None,
                }
            } else {
                None
            };
            if let Some((turn, t)) = fit {
                turns[i] = turn;
                out[i] = t;
            } else if let Some(p) = parent {
                turns[i] = turns[p];
                let between = matches!(bindings[i], Binding::Helper { .. } | Binding::Twist { .. });
                riding[i] = riding[p] || !between;
                out[i] = if riding[p] || between {
                    out[p]
                } else {
                    Affine::about(turns[p], at, out[p].apply(at))
                };
            }
        }
        Ok(out)
    }
}
