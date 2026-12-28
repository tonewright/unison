use unison::chains::Limits;

// Synthetic intake policy. Ignore trace weights, split low-mass forks
// and allow up to half of the weight to be shared.
pub const LIMITS: Limits = Limits {
    min_mass: 1e-9,
    fork_mass: 1e-6,
    max_shared: 0.5,
};
