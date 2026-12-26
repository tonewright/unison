//! Time repeated weighted suggestions on synthetic forks with a shared trunk.
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use unison::{Bone, Rest, Skeleton, chains::*};

fn fork(trunk: usize, tips: usize, tied: bool) -> Skeleton {
    let mut bones = Vec::new();
    let mut push = |parent, x, z| {
        bones.push(Bone {
            parent,
            rest: Some(Rest {
                head: [x, 0., z],
                basis: None,
            }),
            ..Bone::default()
        })
    };
    push(None, 0., 1.);
    for i in 0..trunk {
        push(Some(i), 0.5, 1. - (i as f64) / (trunk as f64));
    }
    for i in 0..tips {
        push(
            Some(trunk),
            0.5,
            if tied || i == 0 {
                0.
            } else {
                0.5 / trunk as f64
            },
        );
    }
    Skeleton::new(bones).unwrap()
}

fn analyze(rig: &Skeleton) -> Chains<'_> {
    let mut rows = vec![
        Evidence {
            role: Role::Strand(Kind::Hair),
            mass: 1.,
            shared: 0.
        };
        rig.bones().len()
    ];
    rows[0].role = Role::Body(0);
    Chains::analyze(
        rig,
        &rows,
        Limits {
            min_mass: 0.,
            fork_mass: 0.,
            max_shared: 0.5,
        },
    )
    .unwrap()
}

fn main() {
    for n in [256, 4096, 32768] {
        let src = fork(n, 1, false);
        let source = analyze(&src);
        for tied in [false, true] {
            let dst = fork(n, n / 4, tied);
            let target = analyze(&dst);
            let run = || source.suggest(black_box(&target), Mode::Declared).unwrap();
            let warmup = run();
            let Ok(Mapping::Swing { joints, .. }) = &warmup[0].mapping else {
                panic!()
            };
            assert_eq!(joints.len(), n + 1);
            let tip = &joints[n].target;
            if tied {
                assert!(matches!(tip,Err(Review::Tie(Comparison::Path,ids)) if ids.len()==n/4));
            } else {
                assert_eq!(*tip, Ok(n + 1));
            }
            let reps = 131072 / n as u32;
            let mut times = [Duration::ZERO; 7];
            for time in &mut times {
                let start = Instant::now();
                for _ in 0..reps {
                    black_box(run());
                }
                *time = start.elapsed() / reps;
            }
            times.sort_unstable();
            println!(
                "trunk {n}, tips {}, tied {tied}, median {:?}",
                n / 4,
                times[3]
            );
        }
    }
}
