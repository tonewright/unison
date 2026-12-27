// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adapted from Overtone f1d095b11 overtone-take-in/src/donor.rs and
//! overtone-borrow/src/{matching,skeleton}.rs. Keep original indices,
//! report source ties and accept prepared votes instead of touching meshes.

use super::*;
use std::collections::{BTreeMap, HashMap};

/// A host-measured contribution toward attaching a loose source root.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vote {
    /// Unattached source root in the prepared view.
    pub root: usize,
    /// Source row that holds a direct target match.
    pub holder: usize,
    /// Positive, finite mass. Multiple contributions per holder are allowed.
    pub mass: f64,
}

/// An immutable source analysis view tied to a target revision.
pub struct Prepared<'i, 'a> {
    intake: &'i Intake<'a>,
    rig: Skeleton,
    representatives: Vec<usize>,
    direct: Vec<Outcome>,
}

fn depths(rig: &Skeleton) -> Vec<usize> {
    let mut depth = vec![0; rig.bones().len()];
    for &i in &rig.parent_first {
        if let Some(p) = rig.bones()[i].parent {
            depth[i] = depth[p] + 1;
        }
    }
    depth
}

fn unique(ids: &[usize], score: impl Fn(usize) -> usize) -> Result<usize, Error> {
    let min = ids.iter().map(|&i| score(i)).min().unwrap();
    let tied: Vec<_> = ids.iter().copied().filter(|&i| score(i) == min).collect();
    if tied.len() == 1 {
        Ok(tied[0])
    } else {
        Err(Error::TiedSources(tied))
    }
}

fn manual(d: &Outcome) -> bool {
    matches!(
        d,
        Outcome::Excluded
            | Outcome::Matched {
                reason: Reason::Override,
                ..
            }
    )
}

fn fold(source: &Skeleton, direct: &mut [Outcome]) -> Result<(Skeleton, Vec<usize>), Error> {
    let depth = depths(source);
    let mut names = HashMap::<_, usize>::new();
    let mut groups = Vec::<Vec<usize>>::new();
    for (i, bone) in source.bones().iter().enumerate() {
        let Some(label) = bone.label() else { continue };
        if manual(&direct[i])
            || source.blocked(i)
            || source.local(i, label)
            || matches!(direct[i], Outcome::Ambiguous { .. })
        {
            continue;
        }
        // Semantic aliases may cross namespaces for matching. Folding
        // changes weight ownership, so retain scope and distinct holders.
        let scope = label.rsplit_once(':').map(|(prefix, _)| prefix);
        let key = (scope, source.key(i, label), direct[i].structural_target());
        let group = *names.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(i);
    }
    let mut rep: Vec<_> = (0..direct.len()).collect();
    for group in groups.iter().filter(|g| g.len() > 1) {
        let first = unique(group, |i| depth[i])?;
        for &i in group {
            rep[i] = first;
            if i != first {
                direct[i] = Outcome::Excluded;
            }
        }
    }
    let mut bones = source.bones().to_vec();
    for (i, bone) in bones.iter_mut().enumerate() {
        bone.parent = if rep[i] == i {
            bone.parent.map(|p| rep[p])
        } else {
            None
        };
    }
    Ok((source.rebuilt(bones)?, rep))
}

fn reconnect(
    source: &Skeleton,
    target: &Skeleton,
    direct: &mut [Outcome],
) -> Result<Skeleton, Error> {
    let mut holders = vec![Vec::new(); target.bones().len()];
    for (i, d) in direct.iter().enumerate() {
        if let Some(t) = d.structural_target() {
            holders[t].push(i);
        }
    }
    // Jump over target ancestors with no source holder.
    let mut up = vec![None; holders.len()];
    for &i in &target.parent_first {
        up[i] = target.bones()[i].parent.and_then(|p| {
            if holders[p].is_empty() {
                up[p]
            } else {
                Some(p)
            }
        });
    }
    let depth = depths(source);
    let mut tree = vec![0; direct.len()];
    let mut bones = source.bones().to_vec();
    for &i in &source.parent_first {
        tree[i] = bones[i].parent.map_or(i, |p| tree[p]);
    }
    for &i in &source.parent_first {
        if tree[i] != i {
            continue;
        }
        let mut ancestor = direct[i].structural_target().and_then(|t| up[t]);
        while let Some(t) = ancestor {
            let eligible: Vec<_> = holders[t]
                .iter()
                .copied()
                .filter(|&j| tree[j] != i)
                .collect();
            if !eligible.is_empty() {
                bones[i].parent = Some(unique(&eligible, |j| usize::MAX - depth[j])?);
                break;
            }
            ancestor = up[t];
        }
    }
    let rig = source.rebuilt(bones)?;
    let depth = depths(&rig);
    for group in holders.iter().filter(|g| g.len() > 1) {
        let keeper = if group.iter().any(|&i| manual(&direct[i])) {
            None
        } else {
            Some(unique(group, |i| depth[i])?)
        };
        for &i in group {
            if Some(i) != keeper && !manual(&direct[i]) {
                direct[i] = Outcome::Unresolved {
                    gap: Gap::NoCandidate,
                    ancestor: None,
                };
            }
        }
    }
    Ok(rig)
}

impl<'a> Intake<'a> {
    /// Opt in to canonical alias folding, reconnection of matched roots and
    /// one automatic direct holder per target. Explicit choices stay independent.
    /// A source tie fails preparation and leaves the original rig usable.
    pub fn prepare(
        &self,
        source: &Skeleton,
        choices: &[Choice],
    ) -> Result<Prepared<'_, 'a>, Error> {
        let mut direct = self.direct(source, choices)?;
        let (folded, representatives) = fold(source, &mut direct)?;
        let rig = reconnect(&folded, self.target.rig, &mut direct)?;
        Ok(Prepared {
            intake: self,
            rig,
            representatives,
            direct,
        })
    }
}

fn common(rig: &Skeleton, depth: &[usize], mut a: usize, mut b: usize) -> Option<usize> {
    while a != b {
        if depth[a] >= depth[b] {
            a = rig.bones()[a].parent?;
        } else {
            b = rig.bones()[b].parent?;
        }
    }
    Some(a)
}

impl Prepared<'_, '_> {
    /// Effective parent links with folded rows detached.
    pub fn skeleton(&self) -> &Skeleton {
        &self.rig
    }
    /// Source row to representative. Remap groups before weight aggregation.
    pub fn representatives(&self) -> &[usize] {
        &self.representatives
    }
    /// Direct holder for each source row, without twists or fallbacks.
    pub fn holders(&self) -> impl Iterator<Item = Option<usize>> + '_ {
        self.direct.iter().map(Outcome::structural_target)
    }

    /// Attach loose roots to the deepest common ancestor of contributing
    /// holders. Across disconnected trees require a unique maximum mass.
    /// Evaluate the votes against the same snapshot and validate the result.
    pub fn with_votes(mut self, votes: &[Vote]) -> Result<Self, Error> {
        if votes.is_empty() {
            return Ok(self);
        }
        let mut totals = BTreeMap::<usize, BTreeMap<usize, f64>>::new();
        for (i, &Vote { root, holder, mass }) in votes.iter().enumerate() {
            if !mass.is_finite()
                || mass <= 0.
                || root >= self.direct.len()
                || self.rig.bones()[root].parent.is_some()
                || self.rig.blocked(root)
                || self.rig.direct_only(root)
                || !matches!(self.direct[root], Outcome::Unresolved { .. })
                || self
                    .direct
                    .get(holder)
                    .and_then(Outcome::structural_target)
                    .is_none()
            {
                return Err(Error::Vote(i));
            }
            let total = totals.entry(root).or_default().entry(holder).or_default();
            *total += mass;
            if !total.is_finite() {
                return Err(Error::Vote(i));
            }
        }
        let depth = depths(&self.rig);
        let mut bones = self.rig.bones().to_vec();
        for (root, map) in totals {
            let mut ids = map.keys().copied();
            let first = ids.next().unwrap();
            let shared = ids.try_fold(first, |a, b| common(&self.rig, &depth, a, b));
            bones[root].parent = Some(if let Some(p) = shared {
                p
            } else {
                let max = map.values().copied().fold(0., f64::max);
                let best: Vec<_> = map
                    .into_iter()
                    .filter_map(|(i, w)| (w == max).then_some(i))
                    .collect();
                if best.len() != 1 {
                    return Err(Error::TiedSources(best));
                }
                best[0]
            });
        }
        self.rig = self.rig.rebuilt(bones)?;
        Ok(self)
    }

    /// Build summaries using the effective hierarchy. Supply masses already
    /// grouped by representative, zero for folded rows. Query only the shared
    /// masses actually needed. Missing measurements fail explicitly.
    pub fn evidence(
        &self,
        roles: &[Role],
        mass: &[f64],
        mut shared: impl FnMut(usize, usize) -> Option<f64>,
    ) -> Result<Vec<Evidence>, Error> {
        if roles.len() != self.direct.len() || mass.len() != roles.len() {
            return Err(ChainError::Length.into());
        }
        let mut rows: Vec<_> = roles
            .iter()
            .zip(mass)
            .map(|(&role, &mass)| Evidence {
                role,
                mass,
                shared: 0.,
            })
            .collect();
        let mut anchor = vec![None; roles.len()];
        for &i in &self.rig.parent_first {
            let parent = self.rig.bones()[i].parent.and_then(|p| anchor[p]);
            rows[i].role = self.rig.role(i, rows[i].role);
            if matches!(
                self.direct[i],
                Outcome::Excluded | Outcome::Ambiguous { .. }
            ) || (self.direct[i].structural_target().is_some()
                && !matches!(roles[i], Role::Body(_)))
            {
                rows[i].role = Role::Protected;
            }
            match rows[i].role {
                Role::Body(_) => anchor[i] = Some(i),
                Role::Protected => (),
                _ => {
                    if let Some(a) = parent {
                        rows[i].shared = shared(i, a).ok_or(Error::MissingShared(i, a))?;
                        anchor[i] = parent;
                    }
                }
            }
        }
        Ok(rows)
    }

    /// Resolve on this view. Folded joints mirror the representative's
    /// decision and contribute no extra mass to the analysis.
    pub fn resolve(&self, rows: &[Evidence]) -> Result<Resolution, Error> {
        self.resolve_with_paths(rows, &[])
    }

    /// Resolve on this view with explicit path choices in original indices.
    pub fn resolve_with_paths(
        &self,
        rows: &[Evidence],
        paths: &[PathChoice],
    ) -> Result<Resolution, Error> {
        for (i, &rep) in self.representatives.iter().enumerate() {
            if i != rep && rows.get(i).is_some_and(|r| r.mass != 0. || r.shared != 0.) {
                return Err(ChainError::Evidence(i).into());
            }
        }
        let mut out = self.intake.finish(&self.rig, rows, &self.direct, paths)?;
        for (i, &rep) in self.representatives.iter().enumerate() {
            if i != rep {
                out.rows[i] = out.rows[rep].clone();
            }
        }
        Ok(out)
    }
}

/// Return a separate symmetric analysis rig. Average paired heads around
/// their mean X midpoint and align unsided body rows to that plane.
/// Unknown and protected rows supply no pairs. No pairs leaves the rig intact.
pub fn centered(rig: &Skeleton, roles: &[Role]) -> Result<Skeleton, Error> {
    if roles.len() != rig.bones().len() {
        return Err(ChainError::Length.into());
    }
    let mut sides = BTreeMap::<_, [Vec<usize>; 2]>::new();
    for (i, bone) in rig.bones().iter().enumerate() {
        if matches!(roles[i], Role::Unknown | Role::Protected) {
            continue;
        }
        if bone.label().is_none() {
            continue;
        }
        if let Some((base, side)) = rig.pair(i) {
            sides.entry(base).or_default()[side].push(i);
        }
    }
    let mut pairs = Vec::new();
    for [left, right] in sides.into_values() {
        if left.is_empty() || right.is_empty() {
            continue;
        }
        let get = |ids: Vec<usize>| {
            if ids.len() != 1 {
                return Err(Error::TiedSources(ids));
            }
            let i = ids[0];
            Ok((i, rig.bones()[i].rest.ok_or(Error::MissingHead(i))?.head))
        };
        pairs.push((get(left)?, get(right)?));
    }
    if pairs.is_empty() {
        return Ok(rig.clone());
    }
    let middle = pairs
        .iter()
        .map(|((_, l), (_, r))| l[0].midpoint(r[0]) / pairs.len() as f64)
        .sum::<f64>();
    let mut bones = rig.bones().to_vec();
    for (i, bone) in bones.iter_mut().enumerate() {
        if matches!(roles[i], Role::Body(_))
            && !rig.blocked(i)
            && rig.side(i).is_empty()
            && let Some(rest) = &mut bone.rest
        {
            rest.head[0] = middle;
        }
    }
    for ((a, l), (b, r)) in pairs {
        let span = l[0].midpoint(-r[0]);
        let y = l[1].midpoint(r[1]);
        let z = l[2].midpoint(r[2]);
        bones[a].rest.as_mut().unwrap().head = [middle + span, y, z];
        bones[b].rest.as_mut().unwrap().head = [middle - span, y, z];
    }
    Ok(rig.rebuilt(bones)?)
}
