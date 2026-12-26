//! Frame latency over a synthetic minute of motion at 60 Hz.
//! Timings exclude animation construction, I/O, host work and skinning.
use contour_math::{around, mat_vec, to_matrix};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use unison::{
    Bone, Rest, Skeleton,
    pose::{Affine, Binding, ContactPlan, Plan, Workspace},
};

const FRAMES: usize = 3600;
const TIPS: [usize; 4] = [3, 6, 9, 12];

fn joint(parent: Option<usize>, head: [f64; 3]) -> Bone {
    Bone {
        parent,
        rest: Some(Rest { head, basis: None }),
        ..Bone::default()
    }
}

fn rig(n: usize) -> Skeleton {
    let mut bones = vec![joint(None, [0.; 3])];
    for side in [-1., 1.] {
        for height in [-1., 1.] {
            let i = bones.len();
            bones.push(joint(Some(0), [0.18 * side, 0., 0.22 * height]));
            bones.push(joint(Some(i), [0.38 * side, 0.12, 0.46 * height]));
            bones.push(joint(Some(i + 1), [0.5 * side, 0., 0.75 * height]));
        }
    }
    // Many short branches below the body instead of a single deep path.
    for i in bones.len()..n {
        let parent = if i % 8 == 0 { i % 13 } else { i - 1 };
        bones.push(joint(
            Some(parent),
            [
                (i % 19) as f64 / 19.,
                (i % 31) as f64 / 31.,
                (i % 47) as f64 / 47.,
            ],
        ));
    }
    Skeleton::new(bones).unwrap()
}

fn report(n: usize, label: &str, times: &mut [Duration]) {
    times.sort_unstable();
    let n_samples = times.len();
    println!(
        "{n} joints {label}, {} samples: median {:?}, p95 {:?}, p99 {:?}",
        n_samples,
        times[n_samples / 2],
        times[n_samples * 95 / 100],
        times[n_samples * 99 / 100]
    );
}

fn run(n: usize) {
    let s = rig(n);
    let links: Vec<_> = (0..n)
        .map(|i| {
            if i > 12 && i % 4 == 0 {
                Binding::Ride
            } else {
                Binding::Match(i)
            }
        })
        .collect();
    let build = || Plan::new(&s, &s, &links, &[]).unwrap();
    let fk = build();
    let coupled = ContactPlan::new(build(), 0, &TIPS, 1e-6, 20).unwrap();
    let mut motion = vec![None; n];
    let mut work = Workspace::default();
    let mut baseline = Workspace::default();
    let mut plain = Vec::with_capacity(FRAMES);
    let mut solved = Vec::with_capacity(FRAMES);
    let mut address = None;
    let mut steps = 0;
    for frame in 0..=FRAMES {
        let u = frame as f64 * 0.037;
        for (i, m) in motion.iter_mut().enumerate() {
            let angle = 0.15 * (u + i as f64 * 0.12).sin();
            *m = Some(Affine {
                m: to_matrix(around([0., 1., 0.], angle)),
                t: [0.; 3],
            });
        }
        let turn = to_matrix(around([0., 0., 1.], 0.23 * (u * 0.7).cos()));
        let goals = TIPS.map(|i| Some(mat_vec(&turn, s.bones()[i].rest.unwrap().head)));
        let start = Instant::now();
        black_box(fk.pose_into(black_box(&motion), &mut baseline).unwrap());
        let elapsed = start.elapsed();
        let start = Instant::now();
        let out = black_box(
            coupled
                .pose_into(black_box(&motion), &goals, &mut work)
                .unwrap(),
        );
        let contact = start.elapsed();
        assert_eq!(*address.get_or_insert(out.as_ptr()), out.as_ptr());
        assert!(
            work.contacts().iter().all(|c| c.unwrap().reached),
            "{frame}: {:?}",
            work.contacts()
        );
        if frame != 0 {
            steps += work.contact_iterations();
            plain.push(elapsed);
            solved.push(contact);
        }
    }
    report(n, "FK", &mut plain);
    report(n, "four contacts", &mut solved);
    println!("mean accepted updates {:.2}", steps as f64 / FRAMES as f64);
}

fn main() {
    for n in [256, 1024, 4096] {
        run(n);
    }
}
