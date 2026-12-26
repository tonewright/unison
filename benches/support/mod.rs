//! Shared timing policy for steady-state microbenchmarks.
use std::time::{Duration, Instant};

/// Return the median per-call time over seven batches.
pub fn median(reps: u32, mut run: impl FnMut()) -> Duration {
    let mut samples = [Duration::ZERO; 7];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..reps {
            run();
        }
        *sample = start.elapsed() / reps;
    }
    samples.sort_unstable();
    samples[samples.len() / 2]
}
