// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Driver construction adapted from Overtone 12ae671bf
//! overtone-borrow/src/{chains,lib}.rs. Mesh evidence comes from the host.

use super::*;
use crate::{
    chains::{Chains, Kind, Mapping, Proposal, Review, Role, Status},
    names,
};

/// Turn structural holder indices into drivers. Consult shared masses
/// only for unmatched body joints between two matches. Equal nearest
/// descendants require an explicit choice. Protected boundaries cut the search.
/// Use the result as an editable array before compiling a [Plan].
pub fn bindings(
    source: &Skeleton,
    holders: &[Option<usize>],
    roles: &[Role],
    mut shared: impl FnMut(usize, usize) -> Option<f64>,
) -> Result<Vec<Binding>, Error> {
    let n = source.bones().len();
    if holders.len() != n || roles.len() != n {
        return Err(Error::Length);
    }
    // Closest matched descendant, distance in edges and whether tied.
    let mut lower = vec![None::<(usize, usize, bool)>; n];
    for &i in source.parent_first.iter().rev() {
        if source.role(i, roles[i]) == Role::Protected {
            continue;
        }
        let Some(p) = source.bones()[i].parent else {
            continue;
        };
        let candidate = if holders[i].is_some() {
            Some((i, 0, false))
        } else {
            lower[i]
        };
        if let Some((j, d, tied)) = candidate {
            lower[p] = match lower[p] {
                Some((other, k, _)) if k == d + 1 => Some((other, k, true)),
                Some(old) if old.1 < d + 1 => Some(old),
                _ => Some((j, d + 1, tied)),
            };
        }
    }
    let mut above = vec![None; n];
    let mut out = vec![Binding::Ride; n];
    for &i in &source.parent_first {
        if let Some(t) = holders[i] {
            out[i] = Binding::Match(t);
        }
        if source.role(i, roles[i]) == Role::Protected {
            continue;
        }
        let parent = source.bones()[i].parent.and_then(|p| above[p]);
        if holders[i].is_some() {
            above[i] = Some(i);
            continue;
        }
        above[i] = parent;
        if !matches!(roles[i], Role::Body(_)) {
            continue;
        }
        let (Some(a), Some((below, _, tied))) = (parent, lower[i]) else {
            continue;
        };
        if tied {
            return Err(Error::AmbiguousHelper(i));
        }
        let mut read = |j| {
            shared(i, j)
                .filter(|v| v.is_finite() && *v >= 0.)
                .ok_or(Error::Shared(i, j))
        };
        let (upper, lower) = (read(a)?, read(below)?);
        if upper == 0. && lower == 0. {
            continue;
        }
        let label = source.bones()[i].label().unwrap_or("");
        out[i] = if source.limb_key(i, &source.key(i, label)).is_some() {
            Binding::Twist { below }
        } else {
            // A finite pair of large masses may overflow on addition.
            let k = upper.max(lower);
            Binding::Helper {
                below,
                share: (lower / k) / (upper / k + lower / k),
            }
        };
    }
    Ok(out)
}

/// Recognize matched upper arm–forearm–hand and thigh–calf–foot chains
/// with canonical or aliased labels. Enable positional reach by passing
/// the desired subset to [Plan::new].
pub fn limbs(source: &Skeleton, drivers: &[Binding]) -> Result<Vec<Limb>, Error> {
    if drivers.len() != source.bones().len() {
        return Err(Error::Length);
    }
    let links: Vec<_> = drivers.iter().copied().map(matched).collect();
    let up = ancestors(source, &links);
    let name = |i: usize| source.pose_word(i);
    let mut out = Vec::new();
    for end in 0..drivers.len() {
        if links[end].is_none() {
            continue;
        }
        let Some(middle) = up[end] else { continue };
        let Some(root) = up[middle] else { continue };
        let word = name(end);
        let (base, side) = names::sided(&word);
        let (a, b) = match base {
            "hand" => ("upper arm", "forearm"),
            "foot" => ("thigh", "calf"),
            _ => continue,
        };
        if names::sided(&name(root)) == (a, side) && names::sided(&name(middle)) == (b, side) {
            out.push(Limb { root, middle, end });
        }
    }
    Ok(out)
}

/// Apply reviewed swing proposals to free groups in the aligned source.
/// Supply target rest axes explicitly. A link references the parent's
/// mapped target, so skipping a target joint keeps the intervening bend.
/// Pass a minimum mean displacement in metres to let unpaired downward
/// strands follow heading alone. Cloth placement stays outside pose mapping.
/// Conflicts and ties fail without changing the input bindings.
pub fn follow(
    source: &Chains<'_>,
    target: &Skeleton,
    drivers: &[Binding],
    proposals: &[Proposal],
    mut axis: impl FnMut(usize) -> Option<Vec3>,
    hang_above: Option<f64>,
) -> Result<Vec<Binding>, Error> {
    let rig = source.skeleton();
    let n = rig.bones().len();
    if n != drivers.len() {
        return Err(Error::Length);
    }
    if hang_above.is_some_and(|x| !x.is_finite() || x < 0.) {
        return Err(Error::InvalidLimit);
    }
    let mut pending = vec![None; n];
    for p in proposals {
        if p.root >= n || pending[p.root].replace(p).is_some() {
            return Err(Error::Chain(p.root));
        }
    }
    let mut out = drivers.to_vec();
    let mut picked = vec![None; n];
    let tree = std::cell::OnceCell::new();
    for group in source.groups().iter().filter(|g| g.status == Status::Free) {
        let Some(p) = pending[group.root].take() else {
            continue;
        };
        let bad = Error::Chain(group.root);
        if group.kind.is_some() && group.kind != p.kind {
            return Err(bad);
        }
        let (root, joints) = match &p.mapping {
            Ok(Mapping::Swing { root, joints }) => (*root, joints),
            Err(Review::NoTarget) | Err(Review::Deferred) if p.kind.is_some() => {
                if let Some(limit) = hang_above
                    && group.members.len() > 1
                {
                    let shape = source.shape(group).map_err(|_| bad)?;
                    if shape.displacement > limit && shape.offset[2] < 0. {
                        if group.members.iter().any(|&i| out[i] != Binding::Ride) {
                            return Err(bad);
                        }
                        out[group.root] = Binding::Hang {
                            down: [0., 0., -1.],
                        };
                    }
                }
                continue;
            }
            Ok(Mapping::Cloth(_))
            | Err(Review::NotHanging | Review::NearBody | Review::Deferred) => continue,
            Err(_) => return Err(bad),
        };
        if !matches!(p.kind, Some(Kind::Hair | Kind::Skirt)) || joints.len() != group.members.len()
        {
            return Err(bad);
        }
        let parent = target.bones().get(root).and_then(|b| b.parent).ok_or(bad)?;
        for j in joints {
            let t = *j.target.as_ref().map_err(|_| bad)?;
            if j.source >= n
                || t >= target.bones().len()
                || picked[j.source].replace((group.root, t)).is_some()
            {
                return Err(bad);
            }
        }
        for &i in &group.members {
            let (owner, t) = picked[i].ok_or(bad)?;
            if owner != group.root || out[i] != Binding::Ride {
                return Err(bad);
            }
            let reference = if i == group.root {
                if t != root {
                    return Err(bad);
                }
                parent
            } else {
                let p = rig.bones()[i].parent.ok_or(bad)?;
                picked[p].ok_or(bad)?.1
            };
            if !tree
                .get_or_init(|| Subtrees::new(target))
                .contains(reference, t)
            {
                return Err(bad);
            }
            let axis = axis(t).and_then(unit).ok_or(Error::Binding(i))?;
            out[i] = Binding::Chain {
                target: t,
                reference,
                axis,
            };
        }
    }
    if let Some(root) = pending.iter().position(Option::is_some) {
        return Err(Error::Chain(root));
    }
    Ok(out)
}
