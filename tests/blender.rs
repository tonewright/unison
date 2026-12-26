//! Optional Blender integration. Set BLENDER to the executable and run
//! cargo test --release --test blender -- --ignored --nocapture.
//! Only the test reads and writes fixtures. The library stays in memory.

use contour_math::{Affine, Vec3, column};
use std::{env, fmt::Write as _, fs, path::Path, process::Command, time::Instant};
use unison::{
    Bone, Rest, Skeleton,
    chains::{Chains, Evidence, Kind, Limits, Mode, Role},
    intake::{Intake, Rules},
    pose::{self, Binding, Fit, Plan, ReachStatus, Workspace},
};

const LIMITS: Limits = Limits {
    min_mass: 1e-9,
    fork_mass: 1e-6,
    max_shared: 0.5,
};
const RECEIVERS: [&str; 3] = ["Direct", "Reach", "Short"];

fn blender(dir: &Path, stage: &str) {
    let exe = env::var_os("BLENDER").unwrap_or_else(|| "blender".into());
    let status = Command::new(exe)
        .args([
            "--background",
            "--factory-startup",
            "--disable-autoexec",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/blender/roundtrip.py"))
        .args(["--", stage])
        .arg(dir)
        .status()
        .expect("set BLENDER to a Blender executable");
    assert!(status.success(), "Blender {stage} failed ({status})");
    assert!(
        dir.join(format!("{stage}.ok")).exists(),
        "Blender did not complete {stage}"
    );
}

struct Fixture {
    skeleton: Skeleton,
    rows: Vec<Evidence>,
    shared: Vec<Vec<f64>>,
    rest: Vec<Affine>,
}

fn read_matrix(values: &str) -> Affine {
    let mut numbers = values
        .split_ascii_whitespace()
        .map(|x| x.parse::<f64>().unwrap());
    let mut next = || numbers.next().unwrap();
    let m = std::array::from_fn(|_| std::array::from_fn(|_| next()));
    let t = std::array::from_fn(|_| next());
    assert!(numbers.next().is_none());
    Affine { m, t }
}

fn fixture(dir: &Path, rig: &str) -> Fixture {
    let mut bones = Vec::new();
    let mut rows = Vec::new();
    let mut shared: Vec<Vec<f64>> = Vec::new();
    let mut rest = Vec::new();
    for line in fs::read_to_string(dir.join(format!("{rig}.tsv")))
        .unwrap()
        .lines()
    {
        let mut row = line.split('\t');
        let name = row.next().unwrap();
        let parent = match row.next().unwrap() {
            "-" => None,
            x => Some(x.parse().unwrap()),
        };
        let m = read_matrix(row.next().unwrap());
        rest.push(m);
        bones.push(Bone {
            name: Some(name.into()),
            parent,
            rest: Some(Rest {
                head: m.t,
                basis: Some(m.m),
            }),
        });
        let role = if name.starts_with("hair ") {
            Role::Strand(Kind::Hair)
        } else {
            Role::Body(0)
        };
        let weights: Vec<_> = row.map(|x| x.parse::<f64>().unwrap()).collect();
        rows.push(Evidence {
            role,
            mass: weights[rows.len()],
            shared: 0.,
        });
        shared.push(weights);
    }
    assert!(shared.iter().all(|r| r.len() == bones.len()));
    let skeleton = Skeleton::new(bones).unwrap();
    for i in 0..rows.len() {
        if let Role::Strand(_) = rows[i].role {
            let mut p = skeleton.bones()[i].parent.unwrap();
            while !matches!(rows[p].role, Role::Body(_)) {
                p = skeleton.bones()[p].parent.unwrap();
            }
            rows[i].shared = shared[i][p];
        }
    }
    Fixture {
        skeleton,
        rows,
        shared,
        rest,
    }
}

fn motion(dir: &Path, target: &Fixture) -> Vec<Vec<Option<Affine>>> {
    let input = fs::read_to_string(dir.join("motion.tsv")).unwrap();
    let inverse: Vec<_> = target.rest.iter().map(|m| m.inverse().unwrap()).collect();
    input
        .lines()
        .map(|line| {
            let frames: Vec<_> = line.split('\t').map(read_matrix).collect();
            assert_eq!(frames.len(), inverse.len());
            frames
                .iter()
                .zip(&inverse)
                .map(|(p, r)| Some(p.then_after(r)))
                .collect()
        })
        .collect()
}

fn solve(dir: &Path, rig: &str, intake: &Intake<'_>, frames: &[Vec<Option<Affine>>]) {
    let fixture = fixture(dir, rig);
    let source = &fixture.skeleton;
    let target = intake.target().skeleton();
    let mapping = intake.prepare(source, &[]).unwrap();
    assert_eq!(source, mapping.skeleton());
    let holders: Vec<_> = mapping.holders().collect();
    let roles: Vec<_> = fixture.rows.iter().map(|r| r.role).collect();
    let drivers =
        pose::bindings(source, &holders, &roles, |i, j| Some(fixture.shared[i][j])).unwrap();
    let fit = pose::align(source, target, &drivers, Fit::Preserve).unwrap();
    let groups = Chains::analyze(&fit.rig, &fixture.rows, LIMITS).unwrap();
    let proposals = groups.suggest(intake.target(), Mode::Declared).unwrap();
    // Blender bone length follows the local +Y column.
    let axis = |t: usize| -> Option<Vec3> { Some(column(&target.bones()[t].rest?.basis?, 1)) };
    let drivers = pose::follow(&groups, target, &drivers, &proposals, axis, None).unwrap();
    assert_eq!(
        drivers
            .iter()
            .filter(|d| matches!(d, Binding::Twist { .. }))
            .count(),
        2
    );
    assert_eq!(
        drivers
            .iter()
            .filter(|d| matches!(d, Binding::Chain { .. }))
            .count(),
        2
    );
    assert!(!drivers.contains(&Binding::Ride));
    let mut limbs = pose::limbs(source, &drivers).unwrap();
    assert_eq!(limbs.len(), 4);
    if rig == "Direct" {
        limbs.clear();
    }
    let plan = Plan::new(&fit.rig, target, &drivers, &limbs)
        .unwrap()
        .with_reach_tolerance(1e-5)
        .unwrap();
    let mut work = Workspace::default();
    let mut output = String::new();
    let mut clamped = 0;
    let mut reached = 0;
    let mut elapsed = std::time::Duration::ZERO;
    for (f, input) in frames.iter().enumerate() {
        let start = Instant::now();
        let out = plan
            .pose_into(input, &mut work)
            .unwrap_or_else(|e| panic!("{rig} frame {}: {e}", f + 1));
        elapsed += start.elapsed();
        for (i, (motion, rest)) in out.iter().zip(&fit.transforms).enumerate() {
            let delta = motion.then_after(rest);
            write!(
                output,
                "{}\t{}",
                f + 1,
                source.bones()[i].name.as_deref().unwrap()
            )
            .unwrap();
            for x in delta.m.into_iter().flatten().chain(delta.t) {
                write!(output, " {x}").unwrap();
            }
            output.push('\n');
        }
        for status in work.reaches() {
            match status {
                ReachStatus::Clamped => clamped += 1,
                ReachStatus::Reached => reached += 1,
                other => panic!("{rig} unexpected {other:?} on frame {}", f + 1),
            }
        }
    }
    assert_eq!(reached + clamped, frames.len() * limbs.len());
    if rig == "Short" {
        assert!(clamped > 0 && reached > 0);
    } else {
        assert_eq!(clamped, 0);
    }
    println!(
        "{rig}: {} frames, {reached} reached, {clamped} clamped, {:?} mean Rust pose",
        frames.len(),
        elapsed / frames.len() as u32
    );
    fs::write(dir.join(format!("{rig}.pose")), output).unwrap();
}

#[test]
#[ignore = "runs isolated factory-startup Blender processes and writes synthetic fixtures under target"]
fn blender_round_trip() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("blender-{stamp}-{}", std::process::id()));
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::create_dir(&dir).unwrap();
    println!("Synthetic scene directory {}", dir.display());
    blender(&dir, "capture");
    let target = fixture(&dir, "Target");
    let frames = motion(&dir, &target);
    assert_eq!(frames.len(), 97);
    let intake = Intake::new(
        &target.skeleton,
        &target.rows,
        Rules {
            radius: 0.03,
            min_drop: 0.5,
            weights: LIMITS,
        },
    )
    .unwrap();
    for name in RECEIVERS {
        solve(&dir, name, &intake, &frames);
    }
    blender(&dir, "bake");
    blender(&dir, "check");
}
