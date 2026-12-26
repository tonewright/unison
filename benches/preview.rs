//! Synthetic, exact-heavy direct correspondence. Run with cargo bench --bench preview.
//! No fixture files or dependencies. Report medians without timing assertions.

use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use unison::{Bone, Matcher, Skeleton, Twists};

fn rig(target: bool) -> Skeleton {
    Skeleton::new(
        (0..256)
            .map(|i| {
                Bone::named(match i {
                    0 if !target => "左足".to_string(),
                    0 => "thigh.L".into(),
                    1 => "head".into(),
                    2 => "forearm twist 1.L".into(),
                    3..=72 => format!("hair {i}.1"),
                    _ => format!("joint {i}"),
                })
            })
            .collect(),
    )
    .unwrap()
}

fn median(reps: u32, mut run: impl FnMut()) -> Duration {
    let mut samples = [Duration::ZERO; 7];
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..reps {
            run();
        }
        *sample = start.elapsed() / reps;
    }
    samples.sort_unstable();
    samples[3]
}

fn main() {
    let one_shot = median(500, || {
        let a = rig(black_box(false));
        let b = rig(black_box(true));
        black_box(Matcher::new(&b).correspond(&a, &[], Twists::Defer).unwrap());
    });
    let source = rig(false);
    let target = rig(true);
    let matcher = Matcher::new(&target);
    let preview = median(2000, || {
        black_box(
            matcher
                .correspond(black_box(&source), &[], Twists::Defer)
                .unwrap(),
        );
    });
    println!(
        "256 joints, median of seven batches. With construction {one_shot:?}, reused target {preview:?}"
    );
}
