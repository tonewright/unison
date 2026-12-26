use super::{Chain, ChainError, Chains, Kind, Status};
use crate::Skeleton;
use std::cell::OnceCell;
use std::collections::HashMap;
mod paths;
mod shape;
use paths::TargetPath;
pub use shape::Shape;

/// Choose whether to infer unnamed strands and place cloth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Compare only declared hair and skirts.
    Declared,
    /// Also infer unknown strands and place cloth in aligned rest space.
    Intake {
        /// Minimum vertical drop divided by straight-line distance from
        /// root to lowest joint, in `[0, 1]`. Equality does not qualify.
        min_drop: f64,
    },
}

/// Comparison that produced tied target indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    /// Nearest target joints disagree on the kind of strand.
    Kind,
    /// Equally close target roots by angle.
    Angle,
    /// Equally close joints along a chosen target path.
    Fraction,
    /// The nearest joints differ across equally long target paths.
    Path,
    /// Equally close target cloth joints.
    Cloth,
}

/// Reason to leave a chain or joint for review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Review {
    /// This mode does not infer a kind or place cloth.
    Deferred,
    /// No eligible target of the requested region or kind.
    NoTarget,
    /// A required head was absent.
    MissingHead,
    /// Overflow or an undefined angle or path length.
    Geometry,
    /// Unknown strand does not descend steeply enough.
    NotHanging,
    /// No target strictly closer than the supporting body joint.
    NearBody,
    /// Reserved for an unsupported branch topology.
    Branch,
    /// Several equally good targets, sorted by original target index.
    Tie(Comparison, Vec<usize>),
}

/// A single proposed link. A joint tie leaves the other links available.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joint {
    /// Original source row.
    pub source: usize,
    /// Proposed target row or reason for review.
    pub target: Result<usize, Review>,
}

/// Selection for an eligible group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mapping {
    /// Hair or skirt follows the target at the nearest azimuth.
    Swing {
        /// Selected target root.
        root: usize,
        /// Links for all source members by distance from their root.
        joints: Vec<Joint>,
    },
    /// Each cloth joint is compared independently.
    Cloth(Vec<Joint>),
}

/// A nonbinding suggestion for one weight-qualified group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    /// Original source root.
    pub root: usize,
    /// Declared or inferred kind, absent if inference failed.
    pub kind: Option<Kind>,
    /// Proposed links or a reason to defer this group.
    pub mapping: Result<Mapping, Review>,
}

type Point = [f64; 3];

/// Select one complete longest target path for a free source strand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathChoice {
    /// Eligible source hair or skirt root.
    pub source: usize,
    /// Free target root of the same kind and region.
    pub target: usize,
    /// Original target row at the end of one longest path.
    pub tip: usize,
}

fn head(rig: &Skeleton, i: usize) -> Result<Point, Review> {
    rig.bones()[i]
        .rest
        .map(|r| r.head)
        .ok_or(Review::MissingHead)
}

fn finite(x: f64) -> Result<f64, Review> {
    x.is_finite().then_some(x).ok_or(Review::Geometry)
}

fn distance(a: Point, b: Point) -> Result<f64, Review> {
    finite((a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]))
}

fn middle(rig: &Skeleton, group: &Chain) -> Result<Point, Review> {
    let mut sum = [0.; 3];
    for &i in &group.members {
        for (s, x) in sum.iter_mut().zip(head(rig, i)?) {
            *s = finite(*s + x)?;
        }
    }
    Ok(sum.map(|x| x / group.members.len() as f64))
}

fn angle(rig: &Skeleton, group: &Chain) -> Result<f64, Review> {
    let at = middle(rig, group)?;
    let anchor = head(rig, group.anchor.ok_or(Review::Geometry)?)?;
    let x = finite(at[0] - anchor[0])?;
    let y = finite(at[1] - anchor[1])?;
    if x == 0. && y == 0. {
        return Err(Review::Geometry);
    }
    Ok(x.atan2(y))
}

#[derive(Default)]
struct Best {
    score: Option<f64>,
    indices: Vec<usize>,
}
impl Best {
    fn add(&mut self, index: usize, score: f64) {
        if self.score.is_none_or(|old| score < old) {
            self.indices.clear();
            self.score = Some(score);
        }
        if self.score == Some(score) {
            self.indices.push(index);
        }
    }

    fn pick(mut self, by: Comparison) -> Result<usize, Review> {
        match self.indices.as_slice() {
            [] => Err(Review::NoTarget),
            &[i] => Ok(i),
            _ => {
                self.indices.sort_unstable();
                Err(Review::Tie(by, self.indices))
            }
        }
    }
}

struct Candidate<'a> {
    group: &'a Chain,
    kind: Kind,
    angle: Result<f64, Review>,
    path: OnceCell<Result<TargetPath, Review>>,
}

fn nearer(
    rig: &Skeleton,
    targets: &[Candidate<'_>],
    at: Point,
    anchor: Point,
    cloth: bool,
) -> Result<(Best, Kind), Review> {
    let limit = distance(at, anchor)?;
    let mut best = Best::default();
    let mut kind = None;
    for t in targets.iter().filter(|t| !cloth || t.kind == Kind::Cloth) {
        for &i in &t.group.members {
            let d = distance(at, head(rig, i)?)?;
            if best.score.is_none_or(|s| d < s) {
                kind = Some(t.kind);
            } else if best.score == Some(d) && kind != Some(t.kind) {
                kind = None;
            }
            best.add(i, d);
        }
    }
    match best.score {
        None => Err(Review::NoTarget),
        Some(d) if d >= limit => Err(Review::NearBody),
        _ => match kind {
            Some(k) => Ok((best, k)),
            None => {
                best.indices.sort_unstable();
                Err(Review::Tie(Comparison::Kind, best.indices))
            }
        },
    }
}

fn infer(
    source: &Skeleton,
    group: &Chain,
    target: &Skeleton,
    targets: &[Candidate<'_>],
    min_drop: f64,
) -> Result<Kind, Review> {
    let root = head(source, group.root)?;
    // At equal lowest heights, require even the shallowest slope to pass.
    let mut lowest = root[2];
    let mut length: f64 = 0.;
    for &i in &group.members {
        let p = head(source, i)?;
        if p[2] < lowest {
            lowest = p[2];
            length = distance(root, p)?;
        } else if p[2] == lowest {
            length = length.max(distance(root, p)?);
        }
    }
    if root[2] - lowest <= min_drop * length {
        return Err(Review::NotHanging);
    }
    let anchor = head(source, group.anchor.ok_or(Review::Geometry)?)?;
    let (_, kind) = nearer(target, targets, middle(source, group)?, anchor, false)?;
    Ok(kind)
}

fn swing(
    source: &Chains<'_>,
    group: &Chain,
    target: &Chains<'_>,
    targets: &[Candidate<'_>],
    kind: Kind,
) -> Result<Mapping, Review> {
    // A missing target needs no azimuth. A vertical orphan strand may
    // still have meaningful reach below the attachment.
    if !targets.iter().any(|t| t.kind == kind) {
        return Err(Review::NoTarget);
    }
    let angle = angle(source.rig, group)?;
    let mut best = Best::default();
    for t in targets.iter().filter(|t| t.kind == kind) {
        let delta = (t.angle.clone()? - angle).abs();
        best.add(t.group.root, delta.min(std::f64::consts::TAU - delta));
    }
    let root = best.pick(Comparison::Angle)?;
    let chosen = targets
        .iter()
        .find(|t| t.group.root == root)
        .ok_or(Review::NoTarget)?;
    let path = chosen
        .path
        .get_or_init(|| TargetPath::new(target, chosen.group))
        .as_ref()
        .map_err(Clone::clone)?;
    let joints = path.links(source, group)?;
    Ok(Mapping::Swing { root, joints })
}

impl Chains<'_> {
    /// Suggest links for each free source group. Only free, declared target
    /// strands in the same caller-defined region participate. Both rigs must
    /// use aligned metre-space frames. An invalid drop ratio fails the call.
    /// No direct correspondences or weights are modified.
    pub fn suggest(&self, target: &Chains<'_>, mode: Mode) -> Result<Vec<Proposal>, ChainError> {
        self.suggest_with_paths(target, mode, &[])
    }

    /// As in [Self::suggest], with explicit root and tip choices before
    /// automatic angle selection. Midpoints can still tie within a path.
    pub fn suggest_with_paths(
        &self,
        target: &Chains<'_>,
        mode: Mode,
        choices: &[PathChoice],
    ) -> Result<Vec<Proposal>, ChainError> {
        if let Mode::Intake { min_drop } = mode
            && !(0.0..=1.0).contains(&min_drop)
        {
            return Err(ChainError::Limits);
        }
        let mut selections = HashMap::new();
        for &choice in choices {
            if selections.insert(choice.source, choice).is_some() {
                return Err(ChainError::Path(choice.source));
            }
        }
        let mut regions = HashMap::<_, Vec<_>>::new();
        for group in target.groups().iter().filter(|g| g.status == Status::Free) {
            if let Some(kind) = group.kind {
                regions.entry(group.region).or_default().push(Candidate {
                    group,
                    kind,
                    angle: angle(target.rig, group),
                    path: OnceCell::new(),
                });
            }
        }
        let mut out = Vec::new();
        for group in self.groups().iter().filter(|g| g.status == Status::Free) {
            let targets = regions.get(&group.region).map_or(&[][..], Vec::as_slice);
            let kind = match (group.kind, mode) {
                (Some(k), _) => Ok(k),
                (None, Mode::Declared) => Err(Review::Deferred),
                (None, Mode::Intake { min_drop }) => {
                    infer(self.rig, group, target.rig, targets, min_drop)
                }
            };
            let resolved = kind.as_ref().ok().copied();
            let mapping = if let Some(choice) = selections.remove(&group.root) {
                let invalid = ChainError::Path(group.root);
                let chosen = targets
                    .iter()
                    .find(|t| {
                        t.group.root == choice.target
                            && t.kind != Kind::Cloth
                            && Some(t.kind) == resolved
                    })
                    .ok_or(invalid)?;
                let path = TargetPath::selected(target, chosen.group, choice.tip).ok_or(invalid)?;
                path.links(self, group).map(|joints| Mapping::Swing {
                    root: choice.target,
                    joints,
                })
            } else {
                kind.and_then(|k| match k {
                    Kind::Cloth if mode == Mode::Declared => Err(Review::Deferred),
                    Kind::Cloth => {
                        let anchor = head(self.rig, group.anchor.ok_or(Review::Geometry)?)?;
                        let joints = group
                            .members
                            .iter()
                            .map(|&source| Joint {
                                source,
                                target: head(self.rig, source).and_then(|at| {
                                    let (best, _) = nearer(target.rig, targets, at, anchor, true)?;
                                    best.pick(Comparison::Cloth)
                                }),
                            })
                            .collect();
                        Ok(Mapping::Cloth(joints))
                    }
                    _ => swing(self, group, target, targets, k),
                })
            };
            out.push(Proposal {
                root: group.root,
                kind: resolved,
                mapping,
            });
        }
        if let Some(&root) = selections.keys().min() {
            return Err(ChainError::Path(root));
        }
        Ok(out)
    }
}
