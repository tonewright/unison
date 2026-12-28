//! Simultaneous model-space point constraints on a shared matched tree.
use super::*;
use contour_math::around;

const ZERO: Vec3 = [0.; 3];

// Bound each pivot's turn before trying successively smaller steps.
const MIN_STEP_RAD: f64 = 1e-12;
const MAX_STEP_RAD: f64 = 0.5;
const MAX_LINE_SEARCH_TRIALS: usize = 10;

/// Actual distance to one active contact after replay, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactReport {
    /// Distance from the returned source joint head to the goal.
    pub error: f64,
    /// Whether this contact met the requested tolerance.
    pub reached: bool,
}

#[derive(Debug)]
struct Edge {
    slot: usize,
    joint: usize,
    rest: Vec3,
}

#[derive(Debug)]
struct Path {
    input: usize,
    end: usize,
    edges: Vec<Edge>,
}

/// A fixed-root, equal-weight point solver. Compiled paths can overlap.
/// Use an FK plan with no analytic reaches. The endpoints and their
/// matched ancestors through the root must have motion in active frames.
#[derive(Debug)]
pub struct ContactPlan {
    plan: Plan,
    root: usize,
    paths: Vec<Path>,
    slots: Vec<Option<usize>>,
    pivots: usize,
    initial: Vec<usize>,
    tolerance: f64,
    iterations: usize,
}

#[derive(Debug, Default)]
pub(super) struct Scratch {
    pub turns: Vec<Quat>,
    trial: Vec<Quat>,
    step: Vec<Vec3>,
    gradient: Vec<Vec3>,
    system: System,
    pub reports: Vec<Option<ContactReport>>,
    pub iterations: usize,
}

// Only active paths contribute rows to the linear system. Each arm's
// original vector stays constant during nonlinear updates for one frame.
#[derive(Debug, Default)]
struct System {
    states: Vec<State>,
    arms: Vec<Arm>,
}

#[derive(Debug)]
struct Arm {
    slot: usize,
    base: Vec3,
    lever: Vec3,
}

#[derive(Debug)]
struct State {
    end: usize,
    range: std::ops::Range<usize>,
    goal: Vec3,
    residual: Vec3,
    direction: Vec3,
    product: Vec3,
}

impl Workspace {
    /// One report per requested endpoint in caller order. Inactive rows
    /// return None. Empty after a failed frame or a plain [Plan] solve.
    pub fn contacts(&self) -> &[Option<ContactReport>] {
        &self.contacts.reports
    }

    /// Number of accepted joint updates in the last coupled solve.
    pub fn contact_iterations(&self) -> usize {
        self.contacts.iterations
    }
}

impl ContactPlan {
    /// Compile unique source endpoints below a common matched source root.
    /// The root can rotate but cannot translate during correction.
    /// Tolerance is a positive distance in metres. The iteration budget
    /// bounds nonlinear updates, including on incompatible requests.
    pub fn new(
        plan: Plan,
        root: usize,
        ends: &[usize],
        tolerance: f64,
        iterations: usize,
    ) -> Result<Self, Error> {
        if ends.is_empty()
            || iterations == 0
            || !tolerance.is_finite()
            || tolerance <= 0.
            || !plan.goals.is_empty()
        {
            return Err(Error::Contacts);
        }
        let n = plan.order.len();
        if !matches!(plan.drivers.get(root), Some(Driver::Match(_))) {
            return Err(Error::Contact(root));
        }
        let mut paths = Vec::with_capacity(ends.len());
        let mut slots = vec![None; n];
        let mut pivots = 0;
        let mut seen = vec![false; n];
        for (input, &end) in ends.iter().enumerate() {
            if end == root || !matches!(plan.drivers.get(end), Some(Driver::Match(_))) || seen[end]
            {
                return Err(Error::Contact(end));
            }
            seen[end] = true;
            let mut edges = Vec::new();
            let mut child = end;
            while child != root {
                let joint = plan.carrier[child].ok_or(Error::Contact(end))?;
                if !matches!(plan.drivers[joint], Driver::Match(_)) {
                    return Err(Error::Contact(end));
                }
                let slot = *slots[joint].get_or_insert_with(|| {
                    pivots += 1;
                    pivots - 1
                });
                edges.push(Edge {
                    slot,
                    joint,
                    rest: sub(plan.joint[child], plan.joint[joint]),
                });
                child = joint;
            }
            paths.push(Path { input, end, edges });
        }
        // Keep all sums in source-index order even if callers reorder goals.
        paths.sort_unstable_by_key(|p| p.end);
        // Only pivot transforms and their ancestors enter the solve. Include
        // physical parents between structural matches for helpers and scale.
        seen.fill(false);
        let mut initial = Vec::new();
        for &i in plan.order.iter().rev() {
            if seen[i] || slots[i].is_some() {
                initial.push(i);
                if let Some(parent) = plan.parent[i] {
                    seen[parent] = true;
                }
            }
        }
        initial.reverse();
        Ok(Self {
            plan,
            root,
            paths,
            slots,
            pivots,
            initial,
            tolerance,
            iterations,
        })
    }

    /// Aligned pivots in original source order, as in [Plan::pivots].
    pub fn pivots(&self) -> &[Vec3] {
        self.plan.pivots()
    }

    /// Evaluate one frame without retaining reports. Use [Self::pose_into]
    /// when the caller must check whether every contact was reached.
    pub fn pose(
        &self,
        now: &[Option<Affine>],
        goals: &[Option<Vec3>],
    ) -> Result<Vec<Affine>, Error> {
        let mut work = Workspace::default();
        self.pose_into(now, goals, &mut work)?;
        Ok(work.out)
    }

    /// Supply one point per endpoint in aligned model space. None disables
    /// that contact. Returns the best accepted pose even on a residual miss.
    /// Check [Workspace::contacts] for the actual result.
    pub fn pose_into<'w>(
        &self,
        now: &[Option<Affine>],
        goals: &[Option<Vec3>],
        work: &'w mut Workspace,
    ) -> Result<&'w [Affine], Error> {
        work.evaluate(|work| self.frame(now, goals, work))
    }

    fn frame(
        &self,
        now: &[Option<Affine>],
        goals: &[Option<Vec3>],
        work: &mut Workspace,
    ) -> Result<(), Error> {
        if goals.len() != self.paths.len() {
            return Err(Error::Length);
        }
        self.plan.prepare(now, work)?;
        work.contacts.reports.resize(goals.len(), None);
        if goals.iter().all(Option::is_none) {
            return self
                .plan
                .pass(&self.plan.order, now, work, Correction::None);
        }
        self.plan.pass(&self.initial, now, work, Correction::None)?;
        let origin = work.out[self.root].apply(self.plan.joint[self.root]);
        let system = &mut work.contacts.system;
        system.arms.clear();
        system.states.clear();
        let mut span = 0.0_f64;
        for path in &self.paths {
            let Some(goal) = goals[path.input] else {
                continue;
            };
            for i in std::iter::once(path.end).chain(path.edges.iter().map(|e| e.joint)) {
                if let Driver::Match(t) = self.plan.drivers[i]
                    && now[t].is_none()
                {
                    return Err(Error::MissingDriver(t));
                }
            }
            let start = system.arms.len();
            let mut length = 0.;
            for edge in &path.edges {
                let base = mat_vec(&work.out[edge.joint].m, edge.rest);
                length += norm(base);
                system.arms.push(Arm {
                    slot: edge.slot,
                    base,
                    lever: ZERO,
                });
            }
            span = span.max(length);
            system.states.push(State {
                end: path.end,
                range: start..system.arms.len(),
                goal: sub(goal, origin),
                residual: ZERO,
                direction: ZERO,
                product: ZERO,
            });
        }
        // Use 0.1% of the longest active path, floored at 1e-12 m so
        // even collapsed paths give the system a positive diagonal.
        let damping = (span * 0.001).max(1e-12).powi(2);
        work.contacts
            .solve(self.pivots, self.iterations, self.tolerance, damping)?;
        // Reconstruct every joint once from the accepted rotations.
        self.plan.pass(
            &self.plan.order,
            now,
            work,
            Correction::Contacts(&self.slots),
        )?;
        for path in &self.paths {
            if let Some(goal) = goals[path.input] {
                let at = work.out[path.end].apply(self.plan.joint[path.end]);
                let error = norm(sub(goal, at));
                if !error.is_finite() {
                    return Err(Error::Geometry(path.end));
                }
                work.contacts.reports[path.input] = Some(ContactReport {
                    error,
                    reached: error <= self.tolerance,
                });
            }
        }
        Ok(())
    }
}

impl System {
    // Each absolute rotation contributes one outgoing vector per path.
    fn measure(&mut self, turns: &[Quat]) -> Result<(f64, f64), Error> {
        let mut cost = 0.;
        let mut worst = 0.0_f64;
        for state in &mut self.states {
            let mut offset = ZERO;
            for arm in &mut self.arms[state.range.clone()] {
                arm.lever = mat_vec(&to_matrix(turns[arm.slot]), arm.base);
                offset = add(offset, arm.lever);
            }
            let residual = sub(state.goal, offset);
            state.residual = residual;
            state.direction = residual;
            let squared = dot(residual, residual);
            cost += squared;
            if !cost.is_finite() {
                return Err(Error::Geometry(state.end));
            }
            worst = worst.max(squared);
        }
        Ok((cost, worst.sqrt()))
    }
}

impl Scratch {
    fn solve(
        &mut self,
        pivots: usize,
        iterations: usize,
        tolerance: f64,
        damping: f64,
    ) -> Result<(), Error> {
        self.turns.resize(pivots, NO_TURN);
        self.turns.fill(NO_TURN);
        self.trial.resize(pivots, NO_TURN);
        self.step.resize(pivots, ZERO);
        self.gradient.resize(pivots, ZERO);
        let (mut cost, mut worst) = self.system.measure(&self.turns)?;
        for _ in 0..iterations {
            if worst <= tolerance {
                break;
            }
            self.solve_step(damping);
            let max = self.step.iter().copied().map(norm).fold(0., f64::max);
            if max < MIN_STEP_RAD || !max.is_finite() {
                break;
            }
            let mut factor = (MAX_STEP_RAD / max).min(1.);
            let mut accepted = false;
            for _ in 0..MAX_LINE_SEARCH_TRIALS {
                for (i, &v) in self.step.iter().enumerate() {
                    let angle = norm(v);
                    self.trial[i] = if angle > 0. {
                        mul(around(scale(v, 1. / angle), angle * factor), self.turns[i])
                    } else {
                        self.turns[i]
                    };
                }
                let (next, max_error) = self.system.measure(&self.trial)?;
                if next < cost {
                    // The accepted trial already populated the next linear system.
                    std::mem::swap(&mut self.trial, &mut self.turns);
                    cost = next;
                    worst = max_error;
                    self.iterations += 1;
                    accepted = true;
                    break;
                }
                factor *= 0.5;
            }
            if !accepted {
                break;
            }
        }
        Ok(())
    }

    // Conjugate gradients on (J J^T + damping I). Apply both products
    // directly along the paths, without forming a dense matrix.
    fn solve_step(&mut self, damping: f64) {
        self.step.fill(ZERO);

        let mut rr: f64 = self
            .system
            .states
            .iter()
            .map(|a| dot(a.residual, a.residual))
            .sum();
        // rr is squared. Stop at 1e-10 of the initial residual norm
        // or after one iteration per XYZ constraint component.
        let limit = rr * 1e-20;
        for _ in 0..3 * self.system.states.len() {
            self.gradient.fill(ZERO);
            for state in &self.system.states {
                for arm in &self.system.arms[state.range.clone()] {
                    let v = cross(arm.lever, state.direction);
                    self.gradient[arm.slot] = add(self.gradient[arm.slot], v);
                }
            }
            let mut denom = 0.;
            for state in &mut self.system.states {
                state.product = scale(state.direction, damping);
                for arm in &self.system.arms[state.range.clone()] {
                    state.product = add(state.product, cross(self.gradient[arm.slot], arm.lever));
                }
                denom += dot(state.direction, state.product);
            }
            if denom <= 0. {
                break;
            }
            let alpha = rr / denom;
            for (v, &dir) in self.step.iter_mut().zip(&self.gradient) {
                *v = add(*v, scale(dir, alpha));
            }
            let mut next = 0.;
            for a in &mut self.system.states {
                a.residual = sub(a.residual, scale(a.product, alpha));
                next += dot(a.residual, a.residual);
            }
            if next <= limit {
                break;
            }
            for a in &mut self.system.states {
                a.direction = add(a.residual, scale(a.direction, next / rr));
            }
            rr = next;
        }
    }
}
