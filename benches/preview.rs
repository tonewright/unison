//! Synthetic, exact-heavy direct correspondence. Run with cargo bench --bench preview.
//! No fixture files or dependencies. Report medians without timing assertions.

mod support;
use std::hint::black_box;
use support::median;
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

fn profiled(n: u32) {
    use unison::naming::{BoneRule, NamingProfile};
    let definition = |prefix: &str| {
        NamingProfile::builder(prefix).rule(
            "joint",
            BoneRule {
                numbered: true,
                ..BoneRule::new(prefix)
            },
        )
    };
    let src = definition("J").compile().unwrap();
    let dst = definition("Bone").compile().unwrap();
    let rig = |prefix: &str| {
        Skeleton::new(
            (1..=n)
                .map(|i| Bone::named(format!("{prefix} {i}.L")))
                .collect(),
        )
        .unwrap()
    };
    let a = rig("J");
    let b = dst.analyze_owned(rig("Bone"));
    let setup = median(16384 / n, || {
        black_box(src.analyze(black_box(&a)));
    });
    let named = src.analyze_owned(a);
    let matcher = Matcher::from_named(&b);
    let preview = median(131072 / n, || {
        black_box(
            matcher
                .correspond_named(black_box(&named), &[], Twists::Defer)
                .unwrap(),
        );
    });
    println!("{n} numbered aliases, source analysis {setup:?}, cached preview {preview:?}");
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
    profiled(256);
    profiled(4096);
}
