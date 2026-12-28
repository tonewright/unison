//! Synthetic correspondence and naming previews. Run with cargo bench --bench preview.
//! No fixture files or dependencies. Report medians without timing assertions.

mod support;
use std::hint::black_box;
use support::median;
use unison::{Bone, Matcher, Outcome, Reason, Skeleton, Twists};

// Keep the total rows per batch fixed as rigs grow. Cheaper operations
// get more rows to reduce the effect of timer resolution.
const ANALYSIS_ROWS: u32 = 16_384;
const PREVIEW_ROWS: u32 = 131_072;
const RENAME_ROWS: u32 = 8_192;

fn rig(target: bool) -> Skeleton {
    Skeleton::new(
        (0..256)
            .map(|i| {
                Bone::named(match i {
                    0 if !target => "左足".to_string(),
                    0 => "thigh.L".into(),
                    1 => "head".into(),
                    2 => "forearm twist 1.L".into(),
                    // Keep the original workload of 70 local hair labels.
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
    let setup = median(ANALYSIS_ROWS / n, || {
        black_box(src.analyze(black_box(&a)));
    });
    let named = src.analyze_owned(a);
    let matcher = Matcher::from_named(&b);
    let preview = || {
        matcher
            .correspond_named(black_box(&named), &[], Twists::Defer)
            .unwrap()
    };
    for (i, outcome) in preview().into_iter().enumerate() {
        assert_eq!(
            outcome,
            Outcome::Matched {
                target: i,
                reason: Reason::Alias
            }
        );
    }
    let cached = median(PREVIEW_ROWS / n, || {
        black_box(preview());
    });
    println!("{n} numbered aliases, source analysis {setup:?}, cached preview {cached:?}");
}

fn mixed(n: u32) {
    use unison::naming::{RenameOptions, RenamePlan, profiles};
    let src = profiles::default();
    let dst = profiles::studio();
    let rig = Skeleton::new(
        (0..n)
            .map(|i| {
                let group = i / 4 + 1;
                Bone::named(match i % 4 {
                    0 => format!("knee helper {group}.R"),
                    1 => format!("face {group}.1"),
                    j => format!("hair {group}.{}.L", j - 1),
                })
            })
            .collect(),
    )
    .unwrap();
    let setup = median(ANALYSIS_ROWS / n, || {
        black_box(src.analyze(black_box(&rig)));
    });
    let named = src.analyze_owned(rig);
    let rename = || RenamePlan::from_named(&named, dst, &RenameOptions::default());
    let plan = rename();
    assert_eq!(plan.order.len(), n as usize);
    let target = dst.analyze_owned(
        Skeleton::new(
            plan.rows
                .into_iter()
                .map(|r| Bone::named(r.proposed.unwrap()))
                .collect(),
        )
        .unwrap(),
    );
    let matcher = Matcher::from_named(&target);
    let preview = || {
        matcher
            .correspond_named(&named, &[], Twists::Defer)
            .unwrap()
    };
    for (i, outcome) in preview().iter().enumerate() {
        assert_eq!(outcome.structural_target(), (i % 4 == 0).then_some(i));
    }
    let cached = median(PREVIEW_ROWS / n, || {
        black_box(preview());
    });
    let edits = median(RENAME_ROWS / n, || {
        black_box(rename());
    });
    println!(
        "{n} mixed labels, source analysis {setup:?}, cached preview {cached:?}, rename {edits:?}"
    );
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
    for n in [256, 512, 4096] {
        profiled(n);
        mixed(n);
    }
}
