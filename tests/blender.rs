//! Optional Blender integration. Set BLENDER to the executable and run
//! cargo test --release --test blender -- --ignored --nocapture.
//! Only the test reads and writes fixtures. The library stays in memory.

use contour_math::{Affine, Vec3, column, norm};
use std::{
    env, fs,
    io::{BufRead, BufReader, BufWriter, Write},
    path::Path,
    process::Command,
    time::Instant,
};
use unison::{
    Bone, Rest, Skeleton,
    chains::{Chains, Evidence, Kind, Mode, Role},
    intake::{Intake, Rules},
    pose::{self, Binding, Fit, Limb, Plan, ReachStatus, Workspace},
};

mod support;
use support::LIMITS;

const LIMB_COUNT: usize = 4;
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

/// Keep sample time independent of the order or density of animation keys.
struct Sample {
    time: f64,
    deltas: Vec<Option<Affine>>,
}

fn motion(path: &Path, target: &Fixture) -> Vec<Sample> {
    let input = BufReader::new(fs::File::open(path).unwrap());
    let inverse: Vec<_> = target.rest.iter().map(|m| m.inverse().unwrap()).collect();
    let mut frames: Vec<_> = input
        .lines()
        .map(|line| {
            let line = line.unwrap();
            let (time, poses) = line.split_once('\t').unwrap();
            let mut poses = poses.split('\t').map(read_matrix);
            let deltas = inverse
                .iter()
                .map(|rest| Some(poses.next().unwrap().then_after(rest)))
                .collect();
            assert!(poses.next().is_none());
            Sample {
                time: time.parse().unwrap(),
                deltas,
            }
        })
        .collect();
    // Capture appends adaptive samples after the base grid.
    frames.sort_unstable_by(|a, b| a.time.total_cmp(&b.time));
    assert!(frames.windows(2).all(|pair| pair[0].time < pair[1].time));
    frames
}

fn compile_plan(fixture: &Fixture, intake: &Intake<'_>, use_ik: bool) -> (Plan, Vec<Affine>) {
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
    assert_eq!(limbs.len(), LIMB_COUNT);
    if !use_ik {
        limbs.clear();
    }
    let plan = Plan::new(&fit.rig, target, &drivers, &limbs)
        .unwrap()
        .with_reach_tolerance(1e-5)
        .unwrap();
    (plan, fit.transforms)
}

fn solve(dir: &Path, rig: &str, intake: &Intake<'_>, frames: &[Sample]) {
    let fixture = fixture(dir, rig);
    let use_ik = rig != "Direct";
    let (plan, transforms) = compile_plan(&fixture, intake, use_ik);
    replay(
        dir,
        rig,
        |now, work| plan.pose_into(now, work),
        &transforms,
        frames,
        if use_ik { LIMB_COUNT } else { 0 },
    );
}

/// Compare direct transfer and simultaneous contacts against Blender's live fork.
fn check_overlap(dir: &Path) {
    let source = fixture(dir, "Follow");
    let target = fixture(dir, "Fork");
    assert_eq!(source.skeleton, target.skeleton);
    let rig = &source.skeleton;
    let index = |name: &str| {
        rig.bones()
            .iter()
            .position(|b| b.name.as_deref() == Some(name))
            .unwrap()
    };
    let drivers: Vec<_> = (0..rig.bones().len()).map(Binding::Match).collect();
    let [a, b] = ["L", "R"].map(|side| Limb {
        root: index("stem"),
        middle: index(&format!("branch.{side}")),
        end: index(&format!("tip.{side}")),
    });
    for pair in [[a, b], [b, a]] {
        Plan::new(rig, rig, &drivers, &pair[..1]).unwrap();
        assert_eq!(
            Plan::new(rig, rig, &drivers, &pair).unwrap_err(),
            pose::Error::Limb(1)
        );
    }
    let frames = motion(&dir.join("fork-motion.tsv"), &target);
    let plan = Plan::new(rig, rig, &drivers, &[]).unwrap();
    replay(
        dir,
        "Follow",
        |now, work| plan.pose_into(now, work),
        &[Affine::IDENTITY; 1 + 2 * 2], // A shared stem and two branch-tip pairs.
        &frames,
        0,
    );

    // Drive each extra hinge from the same branch turn. Direct transfer
    // would miss the live contacts because both link lengths changed.
    let bridge = fixture(dir, "Bridge");
    let source = &bridge.skeleton;
    let drivers: Vec<_> = source
        .bones()
        .iter()
        .map(|bone| {
            let name = bone.name.as_ref().unwrap().replace("hinge.", "branch.");
            Binding::Match(index(&name))
        })
        .collect();
    let local = |i: usize| {
        source
            .bones()
            .iter()
            .position(|b| b.name == rig.bones()[i].name)
            .unwrap()
    };
    let fk = Plan::new(source, rig, &drivers, &[]).unwrap();
    // Solve to one micrometre within 24 updates before Blender rounds the pose.
    let contacts = pose::ContactPlan::new(
        fk,
        local(a.root),
        [a.end, b.end].map(local).as_slice(),
        1e-6,
        24,
    )
    .unwrap();
    let goals = [a.end, b.end].map(|i| (i, target.rest[i].t));
    replay(
        dir,
        "Bridge",
        |now, work| {
            let points = goals.map(|(i, p)| Some(now[i].unwrap().apply(p)));
            contacts.pose_into(now, &points, work)
        },
        &[Affine::IDENTITY; 1 + 2 * 3], // Each branch adds a hinge.
        &frames,
        0,
    );
}

fn replay(
    dir: &Path,
    rig: &str,
    evaluate: impl for<'w> Fn(&[Option<Affine>], &'w mut Workspace) -> Result<&'w [Affine], pose::Error>,
    transforms: &[Affine],
    frames: &[Sample],
    limb_count: usize,
) {
    let mut work = Workspace::default();
    let mut output = BufWriter::new(fs::File::create(dir.join(format!("{rig}.pose"))).unwrap());
    let mut clamped = 0;
    let mut reached = 0;
    let mut elapsed = std::time::Duration::ZERO;
    // Write in scrub order so verification can stream a frame at a time.
    for Sample { time, deltas } in frames.iter().rev() {
        let start = Instant::now();
        let out = evaluate(deltas, &mut work).unwrap_or_else(|e| panic!("{rig} frame {time}: {e}"));
        elapsed += start.elapsed();
        assert_eq!(out.len(), transforms.len(), "{rig} at frame {time}");
        // Keep the receiver's original TSV order, including reversed parents.
        write!(output, "{time}").unwrap();
        for (motion, rest) in out.iter().zip(transforms) {
            let delta = motion.then_after(rest);
            write!(output, "\t").unwrap();
            for x in delta.m.into_iter().flatten().chain(delta.t) {
                write!(output, " {x}").unwrap();
            }
        }
        writeln!(output).unwrap();
        if rig == "Bridge" {
            assert!(work.contact_iterations() > 0);
            assert!(
                work.contacts().iter().all(|r| r.unwrap().reached),
                "frame {time}: {:?}",
                work.contacts()
            );
        }
        for status in work.reaches() {
            match status {
                ReachStatus::Clamped => clamped += 1,
                ReachStatus::Reached => reached += 1,
                other => panic!("{rig} unexpected {other:?} on frame {time}"),
            }
        }
    }
    assert_eq!(reached + clamped, frames.len() * limb_count);
    if rig == "Short" {
        assert!(clamped > 0 && reached > 0);
    }
    println!(
        "{rig}: {} samples, {reached} reached, {clamped} clamped, {:?} mean Rust pose",
        frames.len(),
        elapsed / frames.len() as u32
    );
    output.flush().unwrap();
}

/// Feed each evaluated delta in isolation. Testing the whole rig would
/// reject the scaled ancestor before reaching the child under test.
fn check_inheritance(dir: &Path) {
    let probe = Skeleton::new(vec![Bone {
        rest: Some(Rest {
            head: [0.; 3],
            basis: None,
        }),
        ..Bone::named("probe")
    }])
    .unwrap();
    let plan = Plan::new(&probe, &probe, &[Binding::Match(0)], &[]).unwrap();
    let data = fs::read_to_string(dir.join("inheritance.tsv")).unwrap();
    let mut cases = std::collections::BTreeSet::new();
    for row in data.lines() {
        let mut fields = row.split('\t');
        let bone = fields.next().unwrap();
        let mode = fields.next().unwrap();
        let delta = read_matrix(fields.next().unwrap());
        assert!(matches!(bone, "arm.L" | "elbow.L") && cases.insert((bone, mode)));
        let expected = match mode {
            // The geometric mean preserves the volume of the fixture's chest scale.
            "AVERAGE" => Some((1.4_f64 * 0.8 * 1.12).cbrt()),
            "NONE" => Some(1.),
            "NONE_LEGACY" if bone == "arm.L" => Some(1.),
            "FULL" | "ALIGNED" | "FIX_SHEAR" | "NONE_LEGACY" => None,
            _ => panic!("unexpected mode {mode}"),
        };
        let result = plan.pose(&[Some(delta)]);
        if let Some(size) = expected {
            let out = result.unwrap_or_else(|e| panic!("{bone} {mode}: {e}"))[0];
            assert!(
                (norm(column(&out.m, 0)) - size).abs() < 2e-5,
                "{bone} {mode}"
            );
        } else {
            assert_eq!(result, Err(pose::Error::Frame(0)), "{bone} {mode}");
        }
    }
    assert_eq!(cases.len(), 2 * 6); // Two bones in all six inheritance modes.
}

fn scene_dir(label: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("blender-{label}-{stamp}-{}", std::process::id()));
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::create_dir(&dir).unwrap();
    println!("Synthetic scene directory {}", dir.display());
    dir
}

#[test]
#[ignore = "runs Blender and checks a synthetic animation across two renames"]
fn blender_naming_round_trip() {
    use unison::{
        Gap, Matcher, Outcome, Twists,
        naming::{RenameOptions, RenamePlan, profiles},
    };
    let dir = scene_dir("names");
    blender(&dir, "names_capture");
    let source = profiles::default().analyze_owned(fixture(&dir, "Names").skeleton);
    let forward = RenamePlan::from_named(&source, profiles::studio(), &RenameOptions::default());
    let mut renamed = source.bones().to_vec();
    for (bone, row) in renamed.iter_mut().zip(&forward.rows) {
        bone.name.clone_from(&row.proposed);
    }
    let target = profiles::studio().analyze_owned(Skeleton::new(renamed).unwrap());
    let matches = Matcher::from_named(&target)
        .correspond_named(&source, &[], Twists::Defer)
        .unwrap();
    assert_eq!(matches.len(), 5 + 2 * 8); // Five central bones and eight per side.
    for (i, outcome) in matches.iter().enumerate() {
        let row = &source.rows()[i];
        let expected = if row.blocked() {
            Gap::NoCandidate
        } else if row.local {
            Gap::Chain
        } else if row.limb.is_some() {
            Gap::Twist
        } else {
            assert_eq!(outcome.structural_target(), Some(i));
            continue;
        };
        assert!(matches!(outcome, Outcome::Unresolved {gap, ..} if *gap == expected));
    }
    let reverse = RenamePlan::from_named(&target, profiles::default(), &RenameOptions::default());
    for (stage, plan) in [("studio", forward), ("restore", reverse)] {
        assert_eq!(plan.order.len(), source.rows().len());
        let mut file = BufWriter::new(fs::File::create(dir.join(format!("{stage}.tsv"))).unwrap());
        for i in plan.order {
            let row = &plan.rows[i];
            writeln!(
                file,
                "{i}\t{}\t{}",
                row.original.as_deref().unwrap(),
                row.proposed.as_deref().unwrap()
            )
            .unwrap();
        }
        file.flush().unwrap();
    }
    blender(&dir, "names_check");
}

#[test]
#[ignore = "runs isolated factory-startup Blender processes and writes synthetic fixtures under target"]
fn blender_round_trip() {
    let dir = scene_dir("motion");
    blender(&dir, "capture");
    check_inheritance(&dir);
    check_overlap(&dir);
    let target = fixture(&dir, "Target");
    let frames = motion(&dir.join("motion.tsv"), &target);
    assert!(frames.iter().any(|sample| sample.time.fract() != 0.));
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
    // The mixed constraint on a sheared target distorts the chest.
    // Check rejection before replaying the uniformly scaled target.
    let bad = motion(&dir.join("sheared.tsv"), &target);
    let links: Vec<_> = (0..target.rest.len()).map(Binding::Match).collect();
    let plan = Plan::new(&target.skeleton, &target.skeleton, &links, &[]).unwrap();
    let chest = target
        .skeleton
        .bones()
        .iter()
        .position(|b| b.name.as_deref() == Some("chest"))
        .unwrap();
    assert_eq!(bad.len(), 1);
    assert_eq!(plan.pose(&bad[0].deltas), Err(pose::Error::Frame(chest)));
    for name in RECEIVERS {
        solve(&dir, name, &intake, &frames);
    }
    blender(&dir, "bake");
    blender(&dir, "check");
}
