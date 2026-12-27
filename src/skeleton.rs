use std::fmt;

/// Absolute joint frame in a shared model space, in metres.
/// +Z up, +X the subject's left, -Y forward. Callers convert axes and units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    /// Position of the joint origin.
    pub head: [f64; 3],
    /// Optional linear part, stored by row and multiplying column vectors.
    /// A local point p is placed at basis * p + head.
    pub basis: Option<[[f64; 3]; 3]>,
}

/// A stable row of the input forest. Missing evidence stays absent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bone {
    /// Blank or missing names supply no name evidence. Duplicates are allowed.
    pub name: Option<String>,
    /// Index in the same skeleton, in any order. None marks a root.
    pub parent: Option<usize>,
    /// None for name-only data. A head alone is enough for positional matching.
    pub rest: Option<Rest>,
}

impl Bone {
    /// A named joint with no parent or rest data yet.
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..Self::default()
        }
    }

    pub(crate) fn label(&self) -> Option<&str> {
        self.name.as_deref().filter(|s| !s.trim_start().is_empty())
    }
}

/// A failed invariant, with indices in the original input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkeletonError {
    /// A parent does not refer to a row of this skeleton.
    InvalidParent {
        /// Child row.
        bone: usize,
        /// Invalid reference.
        parent: usize,
    },
    /// A joint on a parent cycle, including self-parenting.
    Cycle(usize),
    /// A head or basis contains a NaN or infinity.
    NonFiniteRest(usize),
}

impl fmt::Display for SkeletonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParent { bone, parent } => {
                write!(f, "bone {bone} has invalid parent {parent}")
            }
            Self::Cycle(bone) => write!(f, "parent cycle through bone {bone}"),
            Self::NonFiniteRest(bone) => write!(f, "nonfinite rest frame on bone {bone}"),
        }
    }
}

impl std::error::Error for SkeletonError {}

/// An immutable, validated forest. Empty forests and multiple roots are valid.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    bones: Vec<Bone>,
    pub(crate) naming: Option<std::sync::Arc<(String, Vec<crate::naming::NameRow>)>>,
    pub(crate) parent_first: Vec<usize>,
}

impl Skeleton {
    /// Validate indices, acyclicity and finite rest data in linear time.
    /// No inversion is needed. A finite basis need not be orthogonal or invertible.
    pub fn new(bones: Vec<Bone>) -> Result<Self, SkeletonError> {
        for (bone, row) in bones.iter().enumerate() {
            if let Some(parent) = row.parent.filter(|&p| p >= bones.len()) {
                return Err(SkeletonError::InvalidParent { bone, parent });
            }
            if let Some(rest) = &row.rest {
                let mut values = rest
                    .head
                    .iter()
                    .chain(rest.basis.iter().flatten().flatten());
                if !values.all(|v| v.is_finite()) {
                    return Err(SkeletonError::NonFiniteRest(bone));
                }
            }
        }

        // Each walk ends at a root or a completed walk. A second visit within
        // the current path proves a cycle. Keep deep hierarchies off the stack.
        let mut visited = vec![false; bones.len()];
        let mut complete = vec![false; bones.len()];
        let mut parent_first = Vec::with_capacity(bones.len());
        let mut path = Vec::new();
        for start in 0..bones.len() {
            let mut cursor = Some(start);
            while let Some(i) = cursor {
                if complete[i] {
                    break;
                }
                if visited[i] {
                    return Err(SkeletonError::Cycle(i));
                }
                visited[i] = true;
                path.push(i);
                cursor = bones[i].parent;
            }
            while let Some(i) = path.pop() {
                complete[i] = true;
                parent_first.push(i);
            }
        }
        Ok(Self {
            bones,
            parent_first,
            naming: None,
        })
    }

    // Parent and rest edits preserve row order and all names.
    pub(crate) fn rebuilt(&self, bones: Vec<Bone>) -> Result<Self, SkeletonError> {
        debug_assert!(
            self.bones
                .iter()
                .map(|b| &b.name)
                .eq(bones.iter().map(|b| &b.name))
        );
        let mut rig = Self::new(bones)?;
        rig.naming.clone_from(&self.naming);
        Ok(rig)
    }

    /// Original rows, in input order.
    pub fn bones(&self) -> &[Bone] {
        &self.bones
    }

    /// Terminal paths of nameless joints, in leaf index order, each from top to tip.
    /// Stop before a fork or a named parent. Include isolated unnamed tips.
    /// This describes topology only. It assigns no strand type or target.
    pub fn unnamed_chains(&self) -> Vec<Vec<usize>> {
        let mut children = vec![0usize; self.bones.len()];
        for p in self.bones.iter().filter_map(|b| b.parent) {
            children[p] += 1;
        }
        let mut paths = Vec::new();
        for (tip, bone) in self.bones.iter().enumerate() {
            if children[tip] != 0 || bone.label().is_some() {
                continue;
            }
            let mut path = vec![tip];
            let mut cursor = bone.parent;
            while let Some(i) = cursor {
                if children[i] != 1 || self.bones[i].label().is_some() {
                    break;
                }
                path.push(i);
                cursor = self.bones[i].parent;
            }
            path.reverse();
            paths.push(path);
        }
        paths
    }
}

// Half-open subtree intervals for arbitrary input order.
pub(crate) struct Subtrees {
    start: Vec<usize>,
    end: Vec<usize>,
}

impl Subtrees {
    pub(crate) fn contains(&self, root: usize, joint: usize) -> bool {
        (self.start[root]..self.end[root]).contains(&self.start[joint])
    }

    pub(crate) fn new(s: &Skeleton) -> Self {
        let n = s.bones().len();
        let mut size = vec![1; n];
        for &i in s.parent_first.iter().rev() {
            if let Some(p) = s.bones()[i].parent {
                size[p] += size[i];
            }
        }
        let mut start = vec![0; n];
        let mut next = vec![0; n];
        let mut root = 0;
        for &i in &s.parent_first {
            let cursor = match s.bones()[i].parent {
                Some(p) => &mut next[p],
                None => &mut root,
            };
            start[i] = *cursor;
            *cursor += size[i];
            next[i] = start[i] + 1;
            size[i] += start[i];
        }
        Self { start, end: size }
    }
}

// Use the same overflow-resistant metric for matching and chain comparisons.
pub(crate) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}
