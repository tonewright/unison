//! Distances follow parent edges. Target choices use complete root-to-tip
//! lengths, including every path tied for the maximum.

use super::{Chain, Chains, Comparison, Joint, Review, distance, finite, head};

pub(super) fn parent(rig: &Chains<'_>, group: &Chain, i: usize) -> usize {
    // All non-root members were admitted through a parent in this group.
    let p = rig.rig.bones()[group.members[i]]
        .parent
        .expect("non-root member");
    rig.slot[p]
}

pub(super) fn lengths(rig: &Chains<'_>, group: &Chain) -> Result<(Vec<f64>, f64), Review> {
    let mut depth = vec![0.; group.members.len()];
    let mut longest = 0_f64;
    for (i, &joint) in group.members.iter().enumerate().skip(1) {
        let p = parent(rig, group, i);
        let edge = distance(head(rig.rig, group.members[p])?, head(rig.rig, joint)?)?;
        depth[i] = finite(depth[p] + edge)?;
        longest = longest.max(depth[i]);
    }
    if depth.len() > 1 && longest == 0. {
        return Err(Review::Geometry);
    }
    Ok((depth, longest))
}

pub(super) enum TargetPath {
    Single {
        members: Vec<usize>,
        depth: Vec<f64>,
    },
    Tied {
        windows: Vec<Window>,
        longest: f64,
    },
}

// Distances for which this joint is nearest on at least one longest path.
// Use the actual neighbors instead of rounded midpoint coordinates.
pub(super) struct Window {
    joint: usize,
    depth: f64,
    before: Option<f64>,
    after: Option<f64>,
    common: bool,
}

impl TargetPath {
    pub(super) fn selected(rig: &Chains<'_>, group: &Chain, tip: usize) -> Option<Self> {
        let shape = rig.shape(group).ok()?;
        let members = shape.path(tip)?;
        let depth = members
            .iter()
            .map(|&j| shape.distances[rig.slot[j]])
            .collect();
        Some(Self::Single { members, depth })
    }

    pub(super) fn new(rig: &Chains<'_>, group: &Chain) -> Result<Self, Review> {
        let (depth, longest) = lengths(rig, group)?;
        let n = depth.len();
        if group
            .members
            .windows(2)
            .all(|pair| rig.rig.bones()[pair[1]].parent == Some(pair[0]))
        {
            return Ok(Self::Single {
                members: group.members.clone(),
                depth,
            });
        }

        // Count deepest leaves below each member, including zero-length
        // terminal edges. Never expand a shared trunk once per leaf.
        let mut tips = vec![0usize; n];
        let mut end = 0;
        for i in (1..n).rev() {
            if tips[i] == 0 && depth[i] == longest {
                tips[i] = 1;
                end = i;
            }
            tips[parent(rig, group, i)] += tips[i];
        }
        if tips[0] == 1 {
            let mut members = Vec::new();
            let mut path = Vec::new();
            loop {
                members.push(group.members[end]);
                path.push(depth[end]);
                if end == 0 {
                    break;
                }
                end = parent(rig, group, end);
            }
            members.reverse();
            path.reverse();
            return Ok(Self::Single {
                members,
                depth: path,
            });
        }

        // The widest winning interval uses the farthest next distinct depth
        // among eligible children. Coincident joints inherit that boundary.
        let mut next = vec![None::<f64>; n];
        for i in (1..n).rev() {
            if tips[i] == 0 {
                continue;
            }
            let p = parent(rig, group, i);
            let d = if depth[p] == depth[i] {
                next[i].unwrap_or(longest)
            } else {
                depth[i]
            };
            next[p] = Some(next[p].map_or(d, |old| old.max(d)));
        }
        let mut previous = vec![None; n];
        let mut windows = Vec::with_capacity(n);
        for i in 0..n {
            if tips[i] == 0 {
                continue;
            }
            if i != 0 {
                let p = parent(rig, group, i);
                previous[i] = if depth[p] == depth[i] {
                    previous[p]
                } else {
                    Some(depth[p])
                };
            }
            windows.push(Window {
                joint: group.members[i],
                depth: depth[i],
                before: previous[i],
                after: next[i],
                common: tips[i] == tips[0],
            });
        }
        Ok(Self::Tied { windows, longest })
    }

    pub(super) fn links(&self, rig: &Chains<'_>, group: &Chain) -> Result<Vec<Joint>, Review> {
        let (mut depth, longest) = lengths(rig, group)?;
        // Project each query once. Dividing every target depth separately
        // can turn the midpoint of 1/3 and 2/3 into a false unique match.
        let extent = match self {
            Self::Single { depth, .. } => depth[depth.len() - 1],
            Self::Tied { longest, .. } => *longest,
        };
        if longest > 0. && longest != extent {
            for d in &mut depth {
                *d = (*d / longest) * extent;
            }
        }
        match self {
            Self::Single {
                members,
                depth: path,
            } => Ok(single_links(group, &depth, members, path)),
            Self::Tied { windows, .. } => Ok(tied_links(group, &depth, windows)),
        }
    }
}

fn single_links(group: &Chain, depth: &[f64], members: &[usize], path: &[f64]) -> Vec<Joint> {
    // For dense, ordered queries walk the target just once. Sparse queries
    // and source forks that revisit earlier depths use binary search.
    let ordered = depth.len() >= path.len() && depth.is_sorted();
    let mut pos = 0;
    group
        .members
        .iter()
        .zip(depth)
        .map(|(&source, &d)| {
            if ordered {
                while pos < path.len() && path[pos] < d {
                    pos += 1;
                }
            } else {
                pos = path.partition_point(|&x| x < d);
            }
            let (left, right) = path.split_at(pos);
            let before = left.last().map_or(f64::INFINITY, |x| d - x);
            let after = right.first().map_or(f64::INFINITY, |x| x - d);
            let gap = before.min(after);
            // Expand only across winners, including coincident joints.
            let mut start = pos;
            let mut end = pos;
            while start > 0 && d - path[start - 1] == gap {
                start -= 1;
            }
            while end < path.len() && path[end] - d == gap {
                end += 1;
            }
            let target = match &members[start..end] {
                [joint] => Ok(*joint),
                tied => {
                    let mut ids = tied.to_vec();
                    ids.sort_unstable();
                    Err(Review::Tie(Comparison::Fraction, ids))
                }
            };
            Joint { source, target }
        })
        .collect()
}

fn tied_links(group: &Chain, depth: &[f64], windows: &[Window]) -> Vec<Joint> {
    // Each winning interval covers one contiguous slice of sorted queries.
    // Charge repeated work to the alternatives actually returned.
    let mut order: Vec<_> = (0..depth.len()).collect();
    order.sort_unstable_by(|&a, &b| depth[a].total_cmp(&depth[b]));
    let mut links: Vec<_> = group
        .members
        .iter()
        .map(|&source| Joint {
            source,
            target: Err(Review::NoTarget),
        })
        .collect();
    // The shared trunk's windows move forward together. Walk each boundary
    // once there, then binary search on branches whose depths can interleave.
    let (mut start, mut end) = (0, 0);
    for w in windows {
        let earlier = |&i: &usize| {
            w.before
                .is_some_and(|prev| depth[i] - prev < w.depth - depth[i])
        };
        let through = |&i: &usize| {
            w.after
                .is_none_or(|next| depth[i] - w.depth <= next - depth[i])
        };
        if w.common {
            while start < order.len() && earlier(&order[start]) {
                start += 1;
            }
            while end < order.len() && through(&order[end]) {
                end += 1;
            }
        } else {
            start = order.partition_point(earlier);
            end = order.partition_point(through);
        }
        for &i in &order[start..end] {
            let target = &mut links[i].target;
            // Write the usual single result in place. Common joints precede
            // every fork, so the first non-common hit makes any tie a path tie.
            match target {
                Err(Review::NoTarget) => *target = Ok(w.joint),
                Ok(first) => {
                    let by = if w.common {
                        Comparison::Fraction
                    } else {
                        Comparison::Path
                    };
                    *target = Err(Review::Tie(by, vec![*first, w.joint]));
                }
                Err(Review::Tie(by, ids)) => {
                    if !w.common {
                        *by = Comparison::Path;
                    }
                    ids.push(w.joint);
                }
                _ => unreachable!("only matches and ties are accumulated"),
            }
        }
    }
    for link in &mut links {
        if let Err(Review::Tie(_, ids)) = &mut link.target {
            ids.sort_unstable();
        }
    }
    links
}
