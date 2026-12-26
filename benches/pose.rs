//! Median time to compile a plan and to apply one frame. Synthetic inputs.
use contour_math::{around, to_matrix};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use unison::{
    Bone, Rest, Skeleton,
    pose::{Affine, Binding, Limb, Plan, Workspace},
};

fn rig(n: usize) -> Skeleton {
    Skeleton::new(
        (0..n)
            .map(|i| Bone {
                parent: i.checked_sub(1),
                rest: Some(Rest {
                    head: [i as f64 / 100., 0., 0.],
                    basis: None,
                }),
                ..Bone::default()
            })
            .collect(),
    )
    .unwrap()
}
fn median(n: u32, mut f: impl FnMut()) -> Duration {
    let mut samples = [Duration::ZERO; 7];
    for d in &mut samples {
        let start = Instant::now();
        for _ in 0..n {
            f();
        }
        *d = start.elapsed() / n;
    }
    samples.sort_unstable();
    samples[3]
}
fn reaches() {
    // Four disjoint limbs with helper descendants. A satisfied reach
    // should not replay descendants on account of a different limb.
    let mut bones = Vec::new();
    let mut limbs = Vec::new();
    for i in 0..4 {
        let root = bones.len();
        limbs.push(Limb {
            root,
            middle: root + 1,
            end: root + 2,
        });
        for j in 0..32 {
            bones.push(Bone {
                parent: (j > 0).then(|| bones.len() - 1),
                rest: Some(Rest {
                    head: [j as f64, i as f64, 0.],
                    basis: None,
                }),
                ..Bone::default()
            });
        }
    }
    let s = Skeleton::new(bones).unwrap();
    let bindings: Vec<_> = (0..128).map(Binding::Match).collect();
    let plan = Plan::new(&s, &s, &bindings, &limbs).unwrap();
    let mut work = Workspace::default();
    let mut now = vec![Some(Affine::IDENTITY); 128];
    for changed in [0, 1, 4] {
        for limb in &limbs[..changed] {
            now[limb.end].as_mut().unwrap().t = [-1., 1., 0.];
        }
        let frame = median(1000, || {
            black_box(plan.pose_into(black_box(&now), &mut work).unwrap());
        });
        println!("128 joints, {changed}/4 reaches need correction    warm frame {frame:?}");
    }
}

fn main() {
    reaches();
    for (n, m) in [(256, 256), (32, 2048), (4096, 4096)] {
        let s = rig(n);
        let t = rig(m);
        let b: Vec<_> = (0..n).map(|i| Binding::Match(i * m / n)).collect();
        let now: Vec<_> = (0..m)
            .map(|i| {
                Some(Affine {
                    m: to_matrix(around([0., 0., 1.], i as f64 / 40.)),
                    t: [0., 0., 0.],
                })
            })
            .collect();
        let compile = median(40, || {
            black_box(Plan::new(&s, &t, &b, &[]).unwrap());
        });
        let p = Plan::new(&s, &t, &b, &[]).unwrap();
        let mut w = Workspace::default();
        let out = p.pose_into(&now, &mut w).unwrap();
        assert_eq!(out.len(), n);
        let address = out.as_ptr();
        let frame = median(100, || {
            black_box(p.pose_into(black_box(&now), &mut w).unwrap());
        });
        assert_eq!(p.pose_into(&now, &mut w).unwrap().as_ptr(), address);
        println!("{n} from {m}    plan {compile:?}   warm frame {frame:?}");
    }
}
