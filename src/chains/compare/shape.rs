// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rest measurements following Overtone f1d095b11 chains.rs, with complete
//! path lengths and all equally long tips retained.

use super::{Chain, Chains, Review, distance, head, middle, paths};

/// Rest measurements in metres. Shared trunks are stored once.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Longest root-to-tip run along edges.
    pub run: f64,
    /// Lowest member Z.
    pub lowest: f64,
    /// Mean head minus root head. Negative Z indicates a downward lean.
    pub offset: [f64; 3],
    /// Length of the mean offset.
    pub displacement: f64,
    tips: Vec<usize>,
    /// Cumulative distances in the order of Chain::members.
    pub distances: Vec<f64>,
    // Parent slot in the measurement, independent of the lifetime of the rig.
    steps: Vec<(usize, usize)>,
}

impl Shape {
    fn new(rig: &Chains<'_>, group: &Chain) -> Result<Self, Review> {
        let (distances, run) = paths::lengths(rig, group)?;
        let root = head(rig.rig, group.root)?;
        let mean = middle(rig.rig, group)?;
        let mut lowest = root[2];
        let mut leaves = vec![true; group.members.len()];
        let mut steps = Vec::with_capacity(leaves.len());
        for (i, &j) in group.members.iter().enumerate() {
            let p = if i == 0 {
                0
            } else {
                let p = paths::parent(rig, group, i);
                leaves[p] = false;
                p
            };
            steps.push((j, p));
            lowest = lowest.min(head(rig.rig, j)?[2]);
        }
        let mut tips: Vec<_> = group
            .members
            .iter()
            .enumerate()
            .filter_map(|(i, _)| (leaves[i] && distances[i] == run).then_some(i))
            .collect();
        tips.sort_unstable_by_key(|&i| steps[i].0);
        let displacement = distance(root, mean)?;
        let offset = std::array::from_fn(|i| mean[i] - root[i]);
        Ok(Self {
            run,
            lowest,
            offset,
            displacement,
            tips,
            distances,
            steps,
        })
    }

    /// Original indices of all tips tied for longest path, in index order.
    pub fn tips(&self) -> impl Iterator<Item = usize> + '_ {
        self.tips.iter().map(|&i| self.steps[i].0)
    }

    /// Materialize a root-to-tip path only for a valid longest tip.
    pub fn path(&self, tip: usize) -> Option<Vec<usize>> {
        let pos = self
            .tips
            .binary_search_by_key(&tip, |&i| self.steps[i].0)
            .ok()?;
        let mut at = self.tips[pos];
        let mut path = Vec::new();
        loop {
            let (j, p) = self.steps[at];
            path.push(j);
            if at == 0 {
                break;
            }
            at = p;
        }
        path.reverse();
        Some(path)
    }

    /// Original member indices and fractions of the longest run. A
    /// singleton is at fraction zero.
    pub fn fractions(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.steps
            .iter()
            .zip(&self.distances)
            .map(|(&(i, _), &d)| (i, if self.run > 0. { d / self.run } else { 0. }))
    }
}

impl Chains<'_> {
    /// Measure all groups on demand, including blended or weightless ones.
    /// Inspect each group's status before using it as a free strand.
    pub fn shapes(&self) -> impl Iterator<Item = (&Chain, Result<Shape, Review>)> + '_ {
        self.groups.iter().map(|g| (g, Shape::new(self, g)))
    }

    pub(crate) fn shape(&self, group: &Chain) -> Result<Shape, Review> {
        Shape::new(self, group)
    }
    pub(crate) fn run(&self, group: &Chain) -> Result<f64, Review> {
        paths::lengths(self, group).map(|(_, run)| run)
    }
}
