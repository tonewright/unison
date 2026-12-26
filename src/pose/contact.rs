//! Simultaneous model-space point constraints on a shared matched tree.
use super::*;
use contour_math::around;

const ZERO: Vec3 = [0.; 3];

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
    levers: Vec<Vec3>,
    states: Vec<State>,
    pub reports: Vec<Option<ContactReport>>,
    pub iterations: usize,
}

#[derive(Default, Debug, Clone, Copy)]
struct State {
    residual: Vec3,
    direction: Vec3,
    product: Vec3,
}

impl Workspace {
    /// One report per requested endpoint in caller order. Inactive rows
    /// return None. Inspect only after a successful frame.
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

    /// Supply one point per endpoint in aligned model space. None disables
    /// that contact. Returns the best accepted pose even on a residual miss.
    /// Check [Workspace::contacts] for the actual result.
    pub fn pose_into<'w>(
        &self,
        now: &[Option<Affine>],
        goals: &[Option<Vec3>],
        work: &'w mut Workspace,
    ) -> Result<&'w [Affine], Error> {
        if goals.len() != self.paths.len() {
            return Err(Error::Length);
        }
        self.plan.prepare(now, work)?;
        self.plan.pass(&self.initial, now, work, Correction::None)?;
        let origin = work.out[self.root].apply(self.plan.joint[self.root]);
        let s = &mut work.contacts;
        s.reports.resize(goals.len(), None);
        s.turns.resize(self.pivots, NO_TURN);
        s.turns.fill(NO_TURN);
        s.trial.resize(self.pivots, NO_TURN);
        s.step.resize(self.pivots, ZERO);
        s.gradient.resize(self.pivots, ZERO);
        s.states.resize(goals.len(), State::default());
        let mut span = 0.0_f64;
        for path in &self.paths {
            if goals[path.input].is_none() {
                continue;
            }
            let mut length = 0.;
            for i in std::iter::once(path.end).chain(path.edges.iter().map(|e| e.joint)) {
                if let Driver::Match(t) = self.plan.drivers[i]
                    && now[t].is_none()
                {
                    return Err(Error::MissingDriver(t));
                }
            }
            for edge in &path.edges {
                length += norm(edge.rest) * work.motion[edge.joint].size;
            }
            span = span.max(length);
        }
        let damping = (span * 0.001).max(1e-12).powi(2);
        let (mut cost, mut worst) = self.measure(
            origin,
            goals,
            &work.out,
            &s.turns,
            &mut s.states,
            &mut s.levers,
        )?;
        for _ in 0..self.iterations {
            if worst <= self.tolerance {
                break;
            }
            self.step(s, damping);
            let max = s.step.iter().copied().map(norm).fold(0., f64::max);
            if max < 1e-12 || !max.is_finite() {
                break;
            }
            let mut factor = (0.5 / max).min(1.);
            let mut accepted = false;
            for _ in 0..10 {
                for (i, &v) in s.step.iter().enumerate() {
                    let angle = norm(v);
                    s.trial[i] = if angle > 0. {
                        mul(around(scale(v, 1. / angle), angle * factor), s.turns[i])
                    } else {
                        s.turns[i]
                    };
                }
                let (next, max_error) = self.measure(
                    origin,
                    goals,
                    &work.out,
                    &s.trial,
                    &mut s.states,
                    &mut s.levers,
                )?;
                if next < cost {
                    std::mem::swap(&mut s.trial, &mut s.turns);
                    cost = next;
                    worst = max_error;
                    s.iterations += 1;
                    accepted = true;
                    break;
                }
                factor *= 0.5;
            }
            if !accepted {
                break;
            }
        }
        // Reconstruct every joint once from the accepted rotations. The last
        // accepted trial already populated the next step's Jacobian and errors.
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
        Ok(&work.out)
    }

    // Matched rotations are absolute. Each contributes only its outgoing
    // bone vector on this path. Trial steps never replay unrelated joints.
    fn measure(
        &self,
        origin: Vec3,
        goals: &[Option<Vec3>],
        base: &[Affine],
        turns: &[Quat],
        states: &mut [State],
        levers: &mut Vec<Vec3>,
    ) -> Result<(f64, f64), Error> {
        levers.clear();
        let mut cost = 0.;
        let mut worst = 0.0_f64;
        for (path, state) in self.paths.iter().zip(states) {
            let mut at = origin;
            for edge in &path.edges {
                let v = mat_vec(&base[edge.joint].m, edge.rest);
                let arm = if goals[path.input].is_some() {
                    mat_vec(&to_matrix(turns[edge.slot]), v)
                } else {
                    ZERO
                };
                at = add(at, arm);
                levers.push(arm);
            }
            let residual = goals[path.input].map_or(ZERO, |g| sub(g, at));
            state.residual = residual;
            state.direction = residual;
            let squared = dot(residual, residual);
            cost += squared;
            if !cost.is_finite() {
                return Err(Error::Geometry(path.end));
            }
            worst = worst.max(squared);
        }
        Ok((cost, worst.sqrt()))
    }

    // Conjugate gradients on (J J^T + damping I). Apply both products
    // directly along the paths, without forming a dense matrix.
    fn step(&self, s: &mut Scratch, damping: f64) {
        s.step.fill(ZERO);

        let mut rr: f64 = s.states.iter().map(|a| dot(a.residual, a.residual)).sum();
        let limit = rr * 1e-20;
        for _ in 0..3 * self.paths.len() {
            s.gradient.fill(ZERO);
            let mut arms = s.levers.iter();
            for (p, a) in self.paths.iter().zip(&s.states) {
                for e in &p.edges {
                    let v = cross(*arms.next().unwrap(), a.direction);
                    s.gradient[e.slot] = add(s.gradient[e.slot], v);
                }
            }
            let mut arms = s.levers.iter();
            let mut denom = 0.;
            for (p, a) in self.paths.iter().zip(&mut s.states) {
                a.product = scale(a.direction, damping);
                for e in &p.edges {
                    a.product = add(a.product, cross(s.gradient[e.slot], *arms.next().unwrap()));
                }
                denom += dot(a.direction, a.product);
            }
            if denom <= 0. {
                break;
            }
            let alpha = rr / denom;
            for (v, &dir) in s.step.iter_mut().zip(&s.gradient) {
                *v = add(*v, scale(dir, alpha));
            }
            let mut next = 0.;
            for a in &mut s.states {
                a.residual = sub(a.residual, scale(a.product, alpha));
                next += dot(a.residual, a.residual);
            }
            if next <= limit {
                break;
            }
            for a in &mut s.states {
                a.direction = add(a.residual, scale(a.direction, next / rr));
            }
            rr = next;
        }
    }
}
