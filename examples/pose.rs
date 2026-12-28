//! An animated target drives a shorter source arm through a full frame.
//! Run with cargo run --example pose.

use contour_math::{IDENTITY3, Vec3, around, norm, sub, to_matrix};
use unison::{
    Bone, Rest, Skeleton,
    chains::{Evidence, Limits, Role},
    intake::{Intake, Rules},
    pose::{Affine, Fit, Plan, ReachStatus, Workspace, align, bindings, limbs},
};

fn arm(length: f64) -> Result<Skeleton, unison::SkeletonError> {
    let names = ["upper arm.L", "forearm.L", "hand.L"];
    Skeleton::new(
        names
            .iter()
            .enumerate()
            .map(|(i, &name)| Bone {
                parent: i.checked_sub(1),
                rest: Some(Rest {
                    head: [length * i as f64, 0., 0.],
                    basis: Some(IDENTITY3),
                }),
                ..Bone::named(name)
            })
            .collect(),
    )
}

// A host that already has absolute rest-to-now deltas can skip this conversion.
fn frame(s: &Skeleton, i: usize) -> Affine {
    let rest = s.bones()[i].rest.unwrap();
    Affine {
        m: rest.basis.unwrap(),
        t: rest.head,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = arm(0.30)?;
    let target_link_m = 0.35;
    let target = arm(target_link_m)?;
    let roles = [Role::Body(0); 3];
    let evidence = roles.map(|role| Evidence {
        role,
        mass: 1.,
        shared: 0.,
    });
    let rules = Rules {
        radius: 0.03,
        min_drop: 0.5,
        weights: Limits {
            min_mass: 0.,
            fork_mass: 0.,
            max_shared: 0.5,
        },
    };
    let matcher = Intake::new(&target, &evidence, rules)?;
    let mapping = matcher.prepare(&source, &[])?;
    let holders: Vec<_> = mapping.holders().collect();
    // In a real adapter, surface ambiguous matches for review first.
    assert_eq!(holders, [Some(0), Some(1), Some(2)]);
    let drivers = bindings(mapping.skeleton(), &holders, &roles, |_, _| None)?;
    let aligned = align(mapping.skeleton(), &target, &drivers, Fit::Preserve)?;
    let constraints = limbs(&aligned.rig, &drivers)?;
    let plan = Plan::new(&aligned.rig, &target, &drivers, &constraints)?;
    let mut work = Workspace::default();

    // Absolute animated joint frames, in the same model coordinates as rest.
    let bend = to_matrix(around([0., 0., 1.], std::f64::consts::FRAC_PI_2));
    let goal: Vec3 = [target_link_m, target_link_m, 0.];
    let animated = [
        frame(&target, 0),
        Affine {
            m: bend,
            t: [target_link_m, 0., 0.],
        },
        Affine { m: bend, t: goal },
    ];
    let now: Vec<_> = animated
        .iter()
        .enumerate()
        .map(|(i, posed)| {
            let inverse = frame(&target, i)
                .inverse()
                .expect("invertible synthetic rest frame");
            Some(posed.then_after(&inverse))
        })
        .collect();
    let posed = plan.pose_into(&now, &mut work)?;
    // The animation result starts in aligned rest. Compose with the
    // alignment once if the original source rest is still in use.
    let wrist = posed[2]
        .then_after(&aligned.transforms[2])
        .then_after(&frame(&source, 2));
    // This reachable right angle should leave only floating-point error in metres.
    assert!(norm(sub(wrist.t, goal)) < 1e-10);
    assert_eq!(work.reaches(), [ReachStatus::Reached]);
    println!("Wrist in metres  {:?}", wrist.t);
    Ok(())
}
