//! Run with cargo bench --bench intake. All joints miss by name and
//! match by position. Compare spread along a single axis with target reuse.
mod support;
use std::hint::black_box;
use support::median;
use unison::{
    Bone, Rest, Skeleton,
    chains::{Evidence, Limits, Role},
    intake::{Decision, Intake, Method, Rules},
};

fn rig(n: usize, axis: usize, tag: &str) -> Skeleton {
    Skeleton::new(
        (0..n)
            .map(|i| {
                let mut head = [0.; 3];
                // Sub-centimetre spacing puts several neighbours inside the search radius.
                head[axis] = i as f64 / 128.;
                Bone {
                    rest: Some(Rest { head, basis: None }),
                    ..Bone::named(format!("{tag} {i}.L"))
                }
            })
            .collect(),
    )
    .unwrap()
}
fn main() {
    let rules = Rules {
        radius: 0.03,
        min_drop: 0.5,
        weights: Limits {
            min_mass: 0.,
            fork_mass: 0.,
            max_shared: 0.5,
        },
    };
    for n in [256, 1024] {
        let rows = vec![
            Evidence {
                role: Role::Body(0),
                mass: 1.,
                shared: 0.
            };
            n
        ];
        for axis in [0, 2] {
            let source = rig(n, axis, "source");
            let target = rig(n, axis, "target");
            let intake = Intake::new(&target, &rows, rules).unwrap();
            let resolve = || intake.resolve(black_box(&source), &rows, &[]).unwrap();
            for (i, row) in resolve().rows.into_iter().enumerate() {
                assert_eq!(
                    row,
                    Decision::Match {
                        target: i,
                        method: Method::Position,
                        distance: Some(0.)
                    }
                );
            }
            let reps = if n == 256 { 30 } else { 3 };
            let elapsed = median(reps, || {
                black_box(resolve());
            });
            println!("{n} joints on axis {axis}, median reused intake {elapsed:?}");
        }
    }
}
