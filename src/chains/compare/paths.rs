//! Distances follow parent edges. Target choices use complete root-to-tip
//! lengths, including every path tied for the maximum.

use super::{Chain, Chains, Comparison, Joint, Review, along, distance, finite, head};

fn parent(rig: &Chains<'_>, group: &Chain, i: usize) -> usize {
    // All non-root members were admitted through a parent in this group.
    let p = rig.rig.bones()[group.members[i]]
        .parent
        .expect("non-root member");
    rig.slot[p]
}

fn lengths(rig: &Chains<'_>, group: &Chain) -> Result<(Vec<f64>, f64), Review> {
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
        let mut windows = Vec::new();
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
            } => Ok(group
                .members
                .iter()
                .copied()
                .zip(depth)
                .map(|(source, f)| Joint {
                    source,
                    target: along(members, path, f),
                })
                .collect()),
            Self::Tied { windows, .. } => Ok(tied_links(group, &depth, windows)),
        }
    }
}

fn tied_links(group: &Chain, depth: &[f64], windows: &[Window]) -> Vec<Joint> {
    // Each winning interval covers one contiguous slice of sorted queries.
    // Charge repeated work to the alternatives actually returned.
    let mut order: Vec<_> = (0..depth.len()).collect();
    order.sort_unstable_by(|&a, &b| depth[a].total_cmp(&depth[b]));
    let mut hits = vec![(true, Vec::new()); depth.len()];
    for w in windows {
        let start = w.before.map_or(0, |prev| {
            order.partition_point(|&i| depth[i] - prev < w.depth - depth[i])
        });
        let end = w.after.map_or(order.len(), |next| {
            order.partition_point(|&i| depth[i] - w.depth <= next - depth[i])
        });
        for &i in &order[start..end] {
            hits[i].0 &= w.common;
            hits[i].1.push(w.joint);
        }
    }
    group
        .members
        .iter()
        .copied()
        .zip(hits)
        .map(|(source, (common, mut ids))| {
            let target = match ids.as_slice() {
                [only] => Ok(*only),
                [] => Err(Review::Geometry),
                _ => {
                    ids.sort_unstable();
                    let by = if common {
                        Comparison::Fraction
                    } else {
                        Comparison::Path
                    };
                    Err(Review::Tie(by, ids))
                }
            };
            Joint { source, target }
        })
        .collect()
}
