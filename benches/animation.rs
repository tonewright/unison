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

const FRAMES: usize = 60 * 60;
const TIPS: [usize; 4] = [3, 6, 9, 12];

fn joint(parent: Option<usize>, head: [f64; 3]) -> Bone {
    Bone {
        parent,
        rest: Some(Rest { head, basis: None }),
        ..Bone::default()
    }
}

fn rig(n: usize) -> (Skeleton, usize) {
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
    let body_len = bones.len();
    for i in body_len..n {
        let parent = if i % 8 == 0 { i % body_len } else { i - 1 };
        // Coprime periods scatter the heads without repeating a short pattern.
        let head = [19, 31, 47].map(|period| (i % period) as f64 / period as f64);
        bones.push(joint(Some(parent), head));
    }
    (Skeleton::new(bones).unwrap(), body_len)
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
    let (s, body_len) = rig(n);
    let links: Vec<_> = (0..n)
        .map(|i| {
            if i >= body_len && i % 4 == 0 {
                Binding::Ride
            } else {
                Binding::Match(i)
            }
        })
        .collect();
    let build = || Plan::new(&s, &s, &links, &[]).unwrap();
    let fk = build();
    // Allow up to 20 updates to reach every tip within one micrometre.
    let coupled = ContactPlan::new(build(), 0, &TIPS, 1e-6, 20).unwrap();
    let mut motion = vec![None; n];
    let mut work = Workspace::default();
    let mut baseline = Workspace::default();
    let mut plain = Vec::with_capacity(FRAMES);
    let mut solved = Vec::with_capacity(FRAMES);
    let mut address = None;
    let mut steps = 0;
    for frame in 0..=FRAMES {
        // Offset the phase per joint and move the goals at a different rate.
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
