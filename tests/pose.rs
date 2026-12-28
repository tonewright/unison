//! Model-space motion on synthetic rigs only.
use Binding::*;
use contour_math::{IDENTITY3, Vec3, around, mat_vec, norm, sub, to_matrix};
use std::f64::consts::FRAC_PI_2;
use unison::{Bone, Rest, Skeleton, pose::*};

// Long enough to expose recursive traversal on the test thread's stack.
const DEEP_CHAIN: usize = 30_000;
// Rigid rotations should preserve unit links to well within a nanometre,
// even when an iterative contact solve leaves a larger endpoint error.
const UNIT_LINK_TOLERANCE_M: f64 = 1e-10;

const X: Vec3 = [1., 0., 0.];
const Y: Vec3 = [0., 1., 0.];
const Z: Vec3 = [0., 0., 1.];
const O: Vec3 = [0.; 3];
const ID: Option<Affine> = Some(Affine::IDENTITY);
fn rig(rows: &[(Option<usize>, Vec3)]) -> Skeleton {
    Skeleton::new(
        rows.iter()
            .enumerate()
            .map(|(i, &(parent, head))| Bone {
                parent,
                rest: Some(Rest { head, basis: None }),
                ..Bone::named(format!("joint {i}"))
            })
            .collect(),
    )
    .unwrap()
}
fn line(n: usize) -> Skeleton {
    rig(&(0..n)
        .map(|i| (i.checked_sub(1), [i as f64, 0., 0.]))
        .collect::<Vec<_>>())
}
fn rotate(axis: Vec3, angle: f64) -> Affine {
    Affine {
        m: to_matrix(around(axis, angle)),
        t: O,
    }
}
fn near(a: Vec3, b: Vec3) {
    assert!(norm(sub(a, b)) < 1e-9, "{a:?} vs {b:?}");
}
fn shifted(to: Vec3) -> Option<Affine> {
    Some(Affine {
        m: IDENTITY3,
        t: to,
    })
}

#[test]
fn parent_order_carriers_uniform_scale_and_missing_motion() {
    let s = rig(&[(Some(2), X), (Some(0), [2., 0., 0.]), (None, O)]);
    let plan = Plan::new(
        &s,
        &line(2),
        &[
            Helper {
                below: 1,
                share: 0.5,
            },
            Match(1),
            Match(0),
        ],
        &[],
    )
    .unwrap();
    let root = Affine {
        m: rotate(Z, FRAC_PI_2).m.map(|r| r.map(|v| 2. * v)),
        t: Z,
    };
    let out = plan.pose(&[Some(root), ID]).unwrap();
    near(out[0].apply(X), [0., 2., 1.]);
    near(out[1].apply([2., 0., 0.]), [0., 4., 1.]);
    near(mat_vec(&out[0].m, X), [2f64.sqrt(), 2f64.sqrt(), 0.]);
    let next = plan.pose(&[Some(root), None]).unwrap();
    assert_eq!(next[0], next[2]);
    assert_eq!(next[1], next[2]);
    assert_eq!(plan.pose(&[None, None]).unwrap(), [Affine::IDENTITY; 3]);
}

#[test]
fn twist_rows_use_projected_pivots_and_remaining_roll_only() {
    let s = rig(&[
        (None, O),
        (Some(0), [0.25, 0.1, 0.]),
        (Some(1), [0.75, 0., 0.]),
        (Some(2), X),
    ]);
    let p = Plan::new(
        &s,
        &line(2),
        &[Match(0), Twist { below: 3 }, Twist { below: 3 }, Match(1)],
        &[],
    )
    .unwrap();
    assert_eq!(p.pivots()[1], [0.25, 0., 0.]);
    let rolled = rotate(Z, 0.7).then_after(&rotate(X, 1.2));
    let result = p.pose(&[ID, Some(rolled)]).unwrap();
    for (i, a) in [(1, 0.3), (2, 0.9)] {
        near(mat_vec(&result[i].m, Y), rotate(X, a).apply(Y));
        near(result[i].apply(p.pivots()[i]), p.pivots()[i]);
    }
    near(result[3].apply(X), X);
}

#[test]
fn bend_is_relative_and_hang_follows_heading() {
    let s = line(4);
    let p = Plan::new(
        &s,
        &line(3),
        &[
            Match(0),
            Chain {
                target: 2,
                reference: 1,
                axis: X,
            },
            Hang { down: Z },
            Ride,
        ],
        &[],
    )
    .unwrap();
    let parent = rotate(Z, 0.3);
    let reference = rotate(Y, 0.9);
    let child = reference.then_after(&rotate(X, 1.4));
    let frame = p
        .pose(&[Some(parent), Some(reference), Some(child)])
        .unwrap();
    near(frame[1].apply(Y), parent.apply(Y));
    let frame = p
        .pose(&[
            Some(parent),
            Some(reference),
            Some(reference.then_after(&rotate(Y, 0.6))),
        ])
        .unwrap();
    near(
        mat_vec(&frame[1].m, X),
        parent.apply(rotate(Y, 0.6).apply(X)),
    );
    near(mat_vec(&frame[2].m, Z), Z);
    assert_eq!(frame[3], frame[2]);
}

const ARM: Limb = Limb {
    root: 0,
    middle: 1,
    end: 2,
};
#[test]
fn reach_preserves_lengths_tip_turn_and_reposes_descendants() {
    let s = line(4);
    let p = Plan::new(&s, &s, &[Match(0), Match(1), Match(2), Ride], &[ARM]).unwrap();
    let mut w = Workspace::default();
    let frame = p
        .pose_into(&[ID, ID, shifted([-1., 1., 0.]), None], &mut w)
        .unwrap();
    near(frame[1].apply(X), X);
    near(frame[2].apply([2., 0., 0.]), [1., 1., 0.]);
    near(frame[3].apply([3., 0., 0.]), [2., 1., 0.]);
    assert_eq!(w.reaches(), [ReachStatus::Reached]);
    let out = p
        .pose_into(&[ID, ID, shifted([-2., 4., 0.]), None], &mut w)
        .unwrap();
    near(out[2].apply([2., 0., 0.]), [0., 2., 0.]);
    assert_eq!(w.reaches(), [ReachStatus::Clamped]);
    for i in 0..3 {
        let mut input = [ID, ID, shifted([-1., 1., 0.]), None];
        input[i] = None;
        let out = p.pose_into(&input, &mut w).unwrap();
        near(out[2].apply([2., 0., 0.]), [2., 0., 0.]);
        assert_eq!(w.reaches(), [ReachStatus::Missing]);
    }
    assert_eq!(
        p.pose_into(&[ID; 4], &mut w).unwrap(),
        [Affine::IDENTITY; 4]
    );
    p.pose_into(&[ID, ID, shifted([-1., 0., 0.]), ID], &mut w)
        .unwrap();
    assert_eq!(w.reaches(), [ReachStatus::Degenerate]);
}

#[test]
fn malformed_inputs_are_errors() {
    let s = line(3);
    let b = [Match(0), Match(1), Match(2)];
    for bad in [
        Helper {
            below: 2,
            share: 1.5,
        },
        Twist { below: 0 },
        Chain {
            target: 8,
            reference: 0,
            axis: X,
        },
        Hang { down: O },
    ] {
        assert!(Plan::new(&s, &s, &[Match(0), bad, Match(2)], &[]).is_err());
    }
    assert!(Plan::new(&s, &s, &b, &[ARM, ARM]).is_err());
    assert!(Plan::new(&s, &s, &b, &[Limb { end: 8, ..ARM }]).is_err());
    let p = Plan::new(&s, &s, &b, &[]).unwrap();
    assert_eq!(p.pose(&[]), Err(Error::Length));
    for invalid in [
        Affine::scaled(-1., O),
        Affine::scaled(0., O),
        Affine::scaled(f64::NAN, O),
        Affine::posed([1., 0., 0., 0.], O, [1., 1., 2.]),
    ] {
        assert_eq!(p.pose(&[ID, Some(invalid), ID]), Err(Error::Frame(1)));
    }
}

#[test]
fn long_helper_chain_uses_no_recursion() {
    let s = line(DEEP_CHAIN);
    let last = DEEP_CHAIN - 1;
    let mut bindings = vec![Ride; DEEP_CHAIN];
    bindings[0] = Match(0);
    bindings[last] = Match(1);
    let p = Plan::new(&s, &line(2), &bindings, &[]).unwrap();
    let out = p.pose(&[shifted(Y), ID]).unwrap();
    near(out[last].apply(O), Y);
}

fn named(names: &[&str], points: &[Vec3]) -> Skeleton {
    Skeleton::new(
        names
            .iter()
            .zip(points)
            .enumerate()
            .map(|(i, (&name, &head))| Bone {
                parent: i.checked_sub(1),
                rest: Some(Rest {
                    head,
                    basis: Some(IDENTITY3),
                }),
                ..Bone::named(name)
            })
            .collect(),
    )
    .unwrap()
}
fn head(r: &Skeleton, i: usize) -> Vec3 {
    r.bones()[i].rest.unwrap().head
}

#[test]
fn rest_fit_preserves_lengths_or_reaches_axially_and_updates_bases() {
    let labels = ["upper arm.L", "forearm.L", "hand.L", "middle 1.L"];
    let a = named(&labels, &[O, X, [2., 0., 0.], [2.5, 0., 0.]]);
    let b = named(&labels, &[Z, [0., 2., 1.], [0., 5., 1.], [0., 6., 1.]]);
    let bindings = [Match(0), Match(1), Match(2), Match(3)];
    let rigid = align(&a, &b, &bindings, Fit::Preserve).unwrap();
    near(head(&rigid.rig, 2), [0., 2., 1.]);
    let fit = align(&a, &b, &bindings, Fit::Target).unwrap();
    for i in 0..4 {
        near(head(&fit.rig, i), head(&b, i));
        near(fit.transforms[i].apply(head(&a, i)), head(&b, i));
    }
    let basis = fit.rig.bones()[1].rest.unwrap().basis.unwrap();
    near(mat_vec(&basis, X), [0., 3., 0.]);
    near(mat_vec(&basis, Y), [-1., 0., 0.]);
    near(head(&a, 2), [2., 0., 0.]);
    let plan = Plan::new(&fit.rig, &b, &bindings, &[]).unwrap();
    assert_eq!(plan.pose(&[ID; 4]).unwrap(), [Affine::IDENTITY; 4]);
}

#[test]
fn height_fit_uses_limb_roots_and_never_flattens_a_rig() {
    let labels = ["hips", "spine 1", "upper arm.L", "forearm.L"];
    let a = named(&labels, &[O, Z, [0., 0., 2.], [0., 0., 3.]]);
    let b = named(&labels, &[O, Z, [0., 0., 4.], [0., 0., 12.]]);
    let links = [Match(0), Match(1), Match(2), Match(3)];
    let fit = align(&a, &b, &links, Fit::Height).unwrap();
    assert_eq!(fit.scale, 2.);
    near(head(&fit.rig, 3), [0., 0., 6.]);
    let flat = named(&labels, &[O, X, Y, O]);
    assert_eq!(align(&a, &flat, &links, Fit::Height).unwrap().scale, 1.);
    assert_eq!(align(&a, &b, &[Ride; 4], Fit::Preserve).unwrap().rig, a);
}

#[test]
fn bilateral_pair_aligns_root_midpoint_with_reordered_children() {
    let make = |points: [Vec3; 3]| {
        let mut bones = named(&["thigh.R", "hips", "thigh.L"], &points)
            .bones()
            .to_vec();
        bones[0].parent = Some(1);
        bones[1].parent = None;
        Skeleton::new(bones).unwrap()
    };
    let a = make([[-1., 0., 0.], Z, X]);
    let b = make([[0., -2., 1.], O, [0., 2., 1.]]);
    let fit = align(&a, &b, &[Match(0), Match(1), Match(2)], Fit::Preserve).unwrap();
    near(head(&fit.rig, 0), [0., -1., 1.]);
    near(head(&fit.rig, 2), [0., 1., 1.]);
}

#[test]
fn rest_fit_follows_deep_unmatched_links_and_rejects_bad_evidence() {
    let a = line(DEEP_CHAIN);
    let last = DEEP_CHAIN - 1;
    let b = rig(&[(None, O), (Some(0), Y)]);
    let mut links = vec![Ride; DEEP_CHAIN];
    links[0] = Match(0);
    links[last] = Match(1);
    let fit = align(&a, &b, &links, Fit::Preserve).unwrap();
    near(head(&fit.rig, last), [0., last as f64, 0.]);
    let missing = Skeleton::new(vec![Bone::named("missing")]).unwrap();
    assert!(matches!(
        align(&line(1), &missing, &[Match(0)], Fit::Target),
        Err(Error::TargetHead(0))
    ));
    assert!(matches!(
        align(&missing, &b, &[Ride], Fit::Height),
        Err(Error::SourceHead(0))
    ));
}

#[test]
fn shared_mass_and_aliases_build_structural_drivers() {
    use unison::chains::Role::Body;
    let s = named(
        &["左腕", "左ひじ", "左手捩１", "helper", "左手首"],
        &[O, X, [1.25, 0., 0.], [1.75, 0., 0.], [2., 0., 0.]],
    );
    let matched = [Some(0), Some(1), None, None, Some(2)];
    let drivers = bindings(&s, &matched, &[Body(0); 5], |_, j| {
        Some(if j == 1 { 3. } else { 1. })
    })
    .unwrap();
    assert_eq!(
        drivers,
        [
            Match(0),
            Match(1),
            Twist { below: 4 },
            Helper {
                below: 4,
                share: 0.25
            },
            Match(2)
        ]
    );
    let found = limbs(&s, &drivers).unwrap();
    assert_eq!(
        found,
        [Limb {
            root: 0,
            middle: 1,
            end: 4
        }]
    );
    Plan::new(&s, &line(3), &drivers, &found).unwrap();
    assert!(matches!(
        bindings(&s, &matched, &[Body(0); 5], |_, _| None),
        Err(Error::Shared(2, 1))
    ));
    let fork = rig(&[(None, O), (Some(0), X), (Some(1), Y), (Some(1), Z)]);
    assert_eq!(
        bindings(
            &fork,
            &[Some(0), None, Some(1), Some(2)],
            &[Body(0); 4],
            |_, _| Some(1.)
        ),
        Err(Error::AmbiguousHelper(1))
    );
}

fn strand(s: &Skeleton) -> unison::chains::Chains<'_> {
    use unison::chains::*;
    let mut rows = vec![
        Evidence {
            role: Role::Strand(Kind::Hair),
            mass: 1.,
            shared: 0.
        };
        s.bones().len()
    ];
    rows[0].role = Role::Body(0);
    Chains::analyze(
        s,
        &rows,
        Limits {
            min_mass: 0.,
            max_shared: 0.5,
            fork_mass: 0.,
        },
    )
    .unwrap()
}

#[test]
fn bend_reference_follows_the_mapped_parent_across_skipped_target_bones() {
    use unison::chains::{Mapping, Mode};
    let a = rig(&[(None, O), (Some(0), X), (Some(1), [1., 0., -2.])]);
    let b = rig(&[
        (None, O),
        (Some(0), X),
        (Some(1), [1., 0., -1.]),
        (Some(2), [1., 0., -2.]),
    ]);
    let src = strand(&a);
    let mut proposals = src.suggest(&strand(&b), Mode::Declared).unwrap();
    let drivers = [Match(0), Ride, Ride];
    let mapped = follow(&src, &b, &drivers, &proposals, |_| Some(Z), None).unwrap();
    assert_eq!(
        mapped[1],
        Chain {
            target: 1,
            reference: 0,
            axis: Z
        }
    );
    assert_eq!(
        mapped[2],
        Chain {
            target: 3,
            reference: 1,
            axis: Z
        }
    );
    let p = Plan::new(&a, &b, &mapped, &[]).unwrap();
    let out = p.pose(&[ID, ID, None, Some(rotate(Y, 0.5))]).unwrap();
    near(mat_vec(&out[2].m, X), rotate(Y, 0.5).apply(X));
    assert_eq!(
        follow(&src, &b, &drivers, &proposals, |_| None, None),
        Err(Error::Binding(1))
    );
    if let Ok(Mapping::Swing { joints, .. }) = &mut proposals[0].mapping {
        joints[1].source = 1;
    }
    assert_eq!(
        follow(&src, &b, &drivers, &proposals, |_| Some(Z), None),
        Err(Error::Chain(1))
    );
    let body = line(1);
    let orphan = src.suggest(&strand(&body), Mode::Declared).unwrap();
    let hanging = follow(&src, &body, &drivers, &orphan, |_| None, Some(1e-4)).unwrap();
    assert_eq!(
        hanging,
        [
            Match(0),
            Hang {
                down: [0., 0., -1.]
            },
            Ride
        ]
    );
}

#[test]
fn reused_workspace_does_not_read_unused_targets_or_stale_corrections() {
    let source = line(4);
    let t = line(6);
    let with_reach = Plan::new(
        &source,
        &t,
        &[Match(0), Match(1), Match(2), Match(3)],
        &[ARM],
    )
    .unwrap();
    let mut w = Workspace::default();
    let mut now = [ID, ID, shifted([-1., 1., 0.]), ID, ID, ID];
    with_reach.pose_into(&now, &mut w).unwrap();
    let other = Plan::new(
        &source,
        &t,
        &[Match(0), Match(1), Match(4), Match(5)],
        &[Limb {
            root: 1,
            middle: 2,
            end: 3,
        }],
    )
    .unwrap();
    now[2] = Some(Affine::scaled(f64::NAN, O));
    now[4] = shifted([-2., 0., 0.]);
    now[5] = shifted([-3., 1., 0.]);
    assert_eq!(
        other.pose_into(&now, &mut w).unwrap(),
        other.pose(&now).unwrap()
    );
    assert_eq!(with_reach.pose_into(&now, &mut w), Err(Error::Frame(2)));
    now[2] = None;
    assert_eq!(
        with_reach.pose_into(&now, &mut w).unwrap(),
        with_reach.pose(&now).unwrap()
    );
    assert_eq!(w.reaches(), [ReachStatus::Missing]);
}

#[test]
fn weighted_spans_share_one_turn_and_drop_missing_contributions() {
    let src = line(3);
    let t = rig(&[(None, O), (Some(0), X), (Some(0), X)]);
    let lean = |along| Lean {
        guide: 0,
        along,
        down: Z,
    };
    let drivers = [Match(0), lean(0.5), lean(1.)];
    let spans = vec![
        Span {
            first: 0,
            last: 1,
            weight: 3.,
        },
        Span {
            first: 0,
            last: 2,
            weight: 1.,
        },
    ];
    let p = Plan::with_guides(&src, &t, &drivers, &[], &[spans]).unwrap();
    let mut w = Workspace::default();
    let turned = Some(rotate(Z, FRAC_PI_2));
    let out = p.pose_into(&[ID, turned, ID], &mut w).unwrap();
    near(mat_vec(&out[1].m, X), rotate(Z, FRAC_PI_2 * 0.375).apply(X));
    near(mat_vec(&out[2].m, X), rotate(Z, FRAC_PI_2 * 0.75).apply(X));
    let out = p.pose_into(&[ID, turned, None], &mut w).unwrap();
    near(mat_vec(&out[2].m, X), Y);
    assert_eq!(
        p.pose_into(&[ID, None, None], &mut w).unwrap(),
        [Affine::IDENTITY; 3]
    );
    assert!(Plan::new(&src, &t, &drivers, &[]).is_err());
    assert!(matches!(
        Plan::with_guides(
            &src,
            &t,
            &drivers,
            &[],
            &[vec![Span {
                first: 1,
                last: 1,
                weight: 1.
            }]]
        ),
        Err(Error::Guide(0))
    ));
}

#[test]
fn three_dimensional_reach_preserves_tip_orientation_and_both_lengths() {
    let s = line(3);
    let p = Plan::new(&s, &s, &[Match(0), Match(1), Match(2)], &[ARM]).unwrap();
    let mut work = Workspace::default();
    for i in -50..=50 {
        let goal = [1., 1., f64::from(i) / 50.];
        let turn = rotate(X, f64::from(i) / 20.);
        let end = Affine::about(turn.m, [2., 0., 0.], goal);
        let out = p.pose_into(&[ID, ID, Some(end)], &mut work).unwrap();
        let elbow = out[1].apply(X);
        near(out[2].apply([2., 0., 0.]), goal);
        near(mat_vec(&out[2].m, Y), turn.apply(Y));
        assert!((norm(elbow) - 1.).abs() < UNIT_LINK_TOLERANCE_M);
        assert!((norm(sub(goal, elbow)) - 1.).abs() < UNIT_LINK_TOLERANCE_M);
        assert_eq!(work.reaches(), [ReachStatus::Reached]);
    }
}

#[test]
fn no_silent_chain_choice_or_unmeasured_roll() {
    use unison::chains::{Mode, Role};
    let a = rig(&[(None, O), (Some(0), X), (Some(1), [1., 0., -2.])]);
    let b = rig(&[
        (None, O),
        (Some(0), X),
        (Some(1), [1., 0., -2.]),
        (Some(1), [1., 0., -2.]),
    ]);
    let src = strand(&a);
    let choices = src.suggest(&strand(&b), Mode::Declared).unwrap();
    assert_eq!(
        follow(
            &src,
            &b,
            &[Match(0), Ride, Ride],
            &choices,
            |_| Some(Z),
            None
        ),
        Err(Error::Chain(1))
    );
    let body = [Role::Body(0); 3];
    let source = named(
        &["forearm.L", "forearm twist 1.L", "hand.L"],
        &[O, X, [2., 0., 0.]],
    );
    let zero = bindings(&source, &[Some(0), None, Some(2)], &body, |_, _| Some(0.)).unwrap();
    assert_eq!(zero[1], Ride);
}

#[test]
fn modest_opposite_axis_roundoff_is_not_animation_scale() {
    // At a rolled joint Blender's float matrices can stretch one axis
    // and shrink another. Their cross product doubles this discrepancy.
    let s = line(1);
    let p = Plan::new(&s, &s, &[Match(0)], &[]).unwrap();
    let turn = rotate(Z, 0.6);
    for size in [0.01, 1., 100.] {
        let mut shear = Affine::scaled(size, O);
        shear.m[0][2] = size * 3e-5;
        assert_eq!(p.pose(&[Some(shear)]), Err(Error::Frame(0)));

        for axis in 0..3 {
            let noisy = |e| {
                let mut scales = [size, size * (1. + e), size * (1. - e)];
                scales.rotate_left(axis);
                turn.then_after(&Affine::posed([1., 0., 0., 0.], O, scales))
            };
            // Straddle the 1e-5 normalized column tolerance on every axis.
            let out = p.pose(&[Some(noisy(9e-6))]).unwrap();
            for v in [X, Y, Z] {
                near(out[0].apply(v), turn.apply(v.map(|x| x * size)));
            }
            assert_eq!(p.pose(&[Some(noisy(1.1e-5))]), Err(Error::Frame(0)));
        }
    }
}

#[test]
fn reach_tolerance_is_relative_opt_in_and_respects_the_pole() {
    let line = line(3);
    let plan = || Plan::new(&line, &line, &[Match(0), Match(1), Match(2)], &[ARM]).unwrap();
    for invalid in [f64::NAN, -0.01, 1.01, f64::INFINITY] {
        assert!(matches!(
            plan().with_reach_tolerance(invalid),
            Err(Error::ReachTolerance)
        ));
    }
    let tolerant = plan().with_reach_tolerance(1e-5).unwrap();
    for size in [0.01, 1., 100.] {
        let uniform = Affine::scaled(size, O);
        let scale = Some(uniform);
        let offset = |v: Vec3| {
            Some(Affine {
                t: v.map(|c| size * c),
                ..uniform
            })
        };
        let noisy = [scale, offset([0., 1e-7, 0.]), offset([-1e-7, 0., 0.])];
        // A tiny shortened endpoint can create a visible bend.
        assert!(plan().pose(&noisy).unwrap()[1].apply(X)[1] > 1e-4 * size);
        assert_eq!(tolerant.pose(&noisy).unwrap(), [uniform; 3]);

        // An equally small overshoot gets reported as clamped, even though
        // the first pose is already within tolerance. Both occur at Blender
        // subframes on the same pair of equal-length arms.
        let mut work = Workspace::default();
        let beyond = [scale, scale, offset([1e-7, 1e-7, 0.])];
        let out = tolerant.pose_into(&beyond, &mut work).unwrap();
        assert_eq!(out, [uniform; 3]);
        assert_eq!(work.reaches(), [ReachStatus::Clamped]);

        // A real goal still has to be solved at any scale.
        let goal = [scale, scale, offset([-1., 1., 0.])];
        near(
            tolerant.pose(&goal).unwrap()[2].apply([2., 0., 0.]),
            [size, size, 0.],
        );
    }

    let bent = rig(&[(None, O), (Some(0), [1., 1., 0.]), (Some(1), [2., 0., 0.])]);
    let plan = Plan::new(&bent, &bent, &[Match(0), Match(1), Match(2)], &[ARM])
        .unwrap()
        .with_reach_tolerance(1e-5)
        .unwrap();
    let out = plan.pose(&[ID, shifted([0., -2., 0.]), ID]).unwrap();
    near(out[1].apply([1., 1., 0.]), [1., -1., 0.]);
    near(out[2].apply([2., 0., 0.]), [2., 0., 0.]);
}

#[test]
fn disjoint_reaches_can_alternate_corrections_without_stale_bends() {
    let s = rig(&[
        (Some(4), X),
        (None, O),
        (Some(0), [2., 0., 0.]),
        (Some(1), X),
        (None, O),
        (Some(3), [2., 0., 0.]),
        (Some(0), Y),
        (Some(3), Y),
    ]);
    let links = [
        Match(0),
        Match(1),
        Match(2),
        Match(3),
        Match(4),
        Match(5),
        Ride,
        Ride,
    ];
    let left = Limb {
        root: 4,
        middle: 0,
        end: 2,
    };
    let right = Limb {
        root: 1,
        middle: 3,
        end: 5,
    };
    let plan = Plan::new(&s, &s, &links, &[left, right]).unwrap();
    let mut work = Workspace::default();
    for (a, b) in [(true, false), (false, true), (true, true), (false, false)] {
        let mut frame = [ID; 8];
        if a {
            frame[2] = shifted([-1., 1., 0.]);
        }
        if b {
            frame[5] = shifted([-1., -1., 0.]);
        }
        let out = plan.pose_into(&frame, &mut work).unwrap();
        for (limb, rows) in [(left, [4, 0, 2, 6]), (right, [1, 3, 5, 7])] {
            let single = Plan::new(&s, &s, &links, &[limb])
                .unwrap()
                .pose(&frame)
                .unwrap();
            for row in rows {
                assert_eq!(out[row], single[row]);
            }
        }
        assert_eq!(work.reaches(), [ReachStatus::Reached; 2]);
    }
}

#[test]
fn shared_and_nested_reach_roots_are_rejected_in_either_order() {
    let fork = rig(&[
        (None, O),
        (Some(0), X),
        (Some(1), [2., 0., 0.]),
        (Some(0), Y),
        (Some(3), [0., 2., 0.]),
    ]);
    let links = [Match(0), Match(1), Match(2), Match(3), Match(4)];
    let branch = Limb {
        root: 0,
        middle: 3,
        end: 4,
    };
    let chain = line(5);
    for (s, other, reversed_error) in [(&fork, branch, 1), (&chain, Limb { root: 2, ..branch }, 0)]
    {
        for limb in [ARM, other] {
            Plan::new(s, s, &links, &[limb]).unwrap();
        }
        // A duplicate root implicates the second goal. A nested root
        // implicates the descendant, even when it appears first.
        for (pair, index) in [([ARM, other], 1), ([other, ARM], reversed_error)] {
            assert_eq!(
                Plan::new(s, s, &links, &pair).unwrap_err(),
                Error::Limb(index)
            );
        }
    }
}

#[test]
fn relative_reach_transfers_extension_on_different_proportions_and_anchors() {
    // Animate a right angle with translated shoulder. The receiver has
    // different upper/lower proportions, a shoulder offset and uniform scale.
    let target = line(3);
    let bind = [Match(0), Match(1), Match(2)];
    let now = [
        Some(Affine::scaled(2., O)),
        Some(Affine::scaled(2., O)),
        Some(Affine {
            m: Affine::scaled(2., O).m,
            t: [-2., 2., 0.],
        }),
    ];
    for (upper, lower) in [(0.23, 0.17), (1.3, 2.7), (0.9, 0.1)] {
        let span = upper + lower;
        let s = rig(&[
            (None, Z),
            (Some(0), [upper, 0., 1.]),
            (Some(1), [span, 0., 1.]),
        ]);
        let make = || Plan::new(&s, &target, &bind, &[ARM]).unwrap();
        let relative = make().with_reach_space(0, ReachSpace::Relative).unwrap();
        let mut work = Workspace::default();
        let out = relative.pose_into(&now, &mut work).unwrap();
        let [root, mid, end] = [0, 1, 2].map(|i| out[i].apply(relative.pivots()[i]));
        near(root, [0., 0., 2.]);
        assert!((norm(sub(mid, root)) - upper * 2.).abs() < 1e-9);
        assert!((norm(sub(end, mid)) - lower * 2.).abs() < 1e-9);
        let min = (upper - lower).abs() * 2.;
        let reach = span.max(min / 2f64.sqrt());
        near(end, [reach, reach, 2.]);
        let expected = if reach > span {
            ReachStatus::Clamped
        } else {
            ReachStatus::Reached
        };
        assert_eq!(work.reaches(), [expected]);
        assert_eq!(
            make()
                .with_reach_space(1, ReachSpace::Relative)
                .unwrap_err(),
            Error::Limb(1)
        );
        let mut missing = now;
        missing[2] = None;
        relative.pose_into(&missing, &mut work).unwrap();
        assert_eq!(work.reaches(), [ReachStatus::Missing]);
    }
}

fn fork() -> Skeleton {
    rig(&[
        (None, O),
        (Some(0), Z),
        (Some(1), [1., 0., 1.]),
        (Some(0), Z),
        (Some(3), [-1., 0., 1.]),
        (Some(2), [1.2, 0., 1.]),
    ])
}

fn fork_plan(s: &Skeleton) -> Plan {
    Plan::new(
        s,
        s,
        &[Match(0), Match(1), Match(2), Match(3), Match(4), Ride],
        &[],
    )
    .unwrap()
}

#[test]
fn coupled_contacts_preserve_both_points_lengths_and_tip_orientation() {
    let s = fork();
    let make = |ends: &[usize]| ContactPlan::new(fork_plan(&s), 0, ends, 1e-8, 32).unwrap();
    let plan = make(&[2, 4]);
    let reversed = make(&[4, 2]);
    let mut work = Workspace::default();
    let mut now = [ID; 6];
    now[2] = Some(rotate(X, 0.42));
    // Generate compatible goals from rotations distinct from the input.
    for i in 0..120 {
        let phase = i as f64 * 0.05;
        let shared = mat_vec(&rotate(Y, phase.sin() * 0.32).m, Z);
        let right = mat_vec(&rotate(Z, phase.cos() * 0.45).m, X);
        let left = mat_vec(&rotate(Y, phase.cos() * 0.42).m, X);
        let a = contour_math::add(shared, right);
        let b = sub(shared, left);
        let out = plan
            .pose_into(&now, &[Some(a), Some(b)], &mut work)
            .unwrap()
            .to_vec();
        assert!(
            work.contacts().iter().all(|r| r.unwrap().reached),
            "{i} {:?}",
            work.contacts()
        );
        let at = |i: usize| out[i].apply(s.bones()[i].rest.unwrap().head);
        near(at(0), O);
        near(at(1), at(3));
        for (i, j) in [(0, 1), (1, 2), (3, 4)] {
            assert!((norm(sub(at(i), at(j))) - 1.).abs() < UNIT_LINK_TOLERANCE_M);
        }
        assert_eq!(out[5], out[2]);
        near(mat_vec(&out[2].m, Y), mat_vec(&now[2].unwrap().m, Y));
        assert_eq!(
            out,
            reversed
                .pose_into(&now, &[Some(b), Some(a)], &mut work)
                .unwrap()
        );
    }
}

#[test]
fn coupled_solver_reports_residuals_and_clears_disabled_contacts() {
    let s = fork();
    const MAX_ITERATIONS: usize = 16;
    let make = |ends: &[usize]| ContactPlan::new(fork_plan(&s), 0, ends, 1e-6, MAX_ITERATIONS);
    for ends in [&[0][..], &[2, 2], &[5], &[9], &[]] {
        assert!(make(ends).is_err());
    }
    let plan = make(&[2, 4]).unwrap();
    let mut w = Workspace::default();
    let now = [ID; 6];
    let impossible = [Some([10., 1., 0.]), Some([-10., 1., 0.])];
    plan.pose_into(&now, &impossible, &mut w).unwrap();
    assert!(
        w.contacts()
            .iter()
            .all(|r| !r.unwrap().reached && r.unwrap().error >= 8.)
    );
    assert!(w.contact_iterations() <= MAX_ITERATIONS);
    let mut partial = now;
    partial[3] = None;
    assert_eq!(
        plan.pose_into(&partial, &impossible, &mut w),
        Err(Error::MissingDriver(3))
    );
    assert!(w.contacts().is_empty());
    assert_eq!(w.contact_iterations(), 0);
    let goal = [Some([0.6, 0.8, 1.]), None];
    plan.pose_into(&partial, &goal, &mut w).unwrap();
    assert!(w.contacts()[0].unwrap().reached);
    assert_eq!(w.contacts()[1], None);
    assert!(w.contact_iterations() > 0);
    assert_eq!(plan.pose_into(&now, &[], &mut w), Err(Error::Length));
    assert!(w.contacts().is_empty());
    assert_eq!(w.contact_iterations(), 0);
    assert_eq!(
        plan.pose_into(&now, &[None, None], &mut w).unwrap(),
        &[Affine::IDENTITY; 6]
    );
    assert_eq!(w.contacts(), [None, None]);
    assert_eq!(w.contact_iterations(), 0);
    assert_eq!(
        plan.pose_into(&now, &[Some([f64::NAN; 3]), None], &mut w),
        Err(Error::Geometry(2))
    );
    assert!(w.contacts().is_empty());
}

#[test]
fn coupled_sparse_pass_keeps_scale_helpers_and_unrelated_branches_fresh() {
    // The contact root is below a scaled parent. The twist lies between
    // two structural links. Neither the tip nor the other tree is a pivot.
    let s = rig(&[
        (Some(4), [2., 1., 0.]),
        (None, O),
        (Some(3), [1.5, 0., 0.]),
        (Some(5), X),
        (Some(2), [2., 0., 0.]),
        (None, O),
    ]);
    let links = [
        Match(0),
        Match(1),
        Twist { below: 4 },
        Match(3),
        Match(4),
        Match(5),
    ];
    const TOLERANCE_M: f64 = 1e-8;
    let fk = Plan::new(&s, &s, &links, &[]).unwrap();
    let plan = ContactPlan::new(fk, 3, &[0], TOLERANCE_M, 20).unwrap();
    let mut work = Workspace::default();
    for size in [2., 0.7, 1., 1.4] {
        let mut now = [ID; 6];
        now[5] = Some(Affine::scaled(size, O));
        now[1] = shifted([size, 1., 2.]);
        let goal = [size * 1.6, size * 1.2, 0.];
        let out = plan.pose_into(&now, &[Some(goal)], &mut work).unwrap();
        assert_eq!(out[1], now[1].unwrap());
        near(out[3].apply(X), [size, 0., 0.]);
        near(out[2].apply([1.5, 0., 0.]), out[3].apply([1.5, 0., 0.]));
        assert!(norm(sub(out[0].apply([2., 1., 0.]), goal)) <= TOLERANCE_M);
        assert!(work.contacts()[0].unwrap().reached);
    }
}

#[test]
fn frame_outputs_and_reports_are_published_together() {
    let source = fork();
    let plan = ContactPlan::new(fork_plan(&source), 0, &[2, 4], 1e-6, 16).unwrap();
    let now = [ID; 6];
    let goals = [Some([0.6, 0.8, 1.]), None];
    let mut work = Workspace::default();
    assert!(work.transforms().is_empty());
    plan.pose_into(&now, &goals, &mut work).unwrap();
    let transforms = work.transforms();
    let report = work.contacts()[0].unwrap();
    assert_eq!(transforms, plan.pose(&now, &goals).unwrap());
    assert_eq!(
        report.error,
        norm(sub(
            goals[0].unwrap(),
            transforms[2].apply(plan.pivots()[2])
        ))
    );
    assert_eq!(plan.pose_into(&now, &[], &mut work), Err(Error::Length));
    assert!(work.transforms().is_empty());
    assert!(work.contacts().is_empty());

    // A failure while solving the second limb must also clear the first status.
    let s = rig(&[
        (None, O),
        (Some(0), X),
        (Some(1), [2., 0., 0.]),
        (None, O),
        (Some(3), X),
        (Some(4), [2., 0., 0.]),
    ]);
    let links = [Match(0), Match(1), Match(2), Match(3), Match(4), Match(5)];
    let limbs = [
        ARM,
        Limb {
            root: 3,
            middle: 4,
            end: 5,
        },
    ];
    let plain = Plan::new(&s, &s, &links, &limbs).unwrap();
    let mut bad = now;
    bad[5] = shifted([f64::MAX; 3]);
    assert_eq!(plain.pose_into(&bad, &mut work), Err(Error::Geometry(3)));
    assert!(work.transforms().is_empty());
    assert!(work.reaches().is_empty());
    plain.pose_into(&now, &mut work).unwrap();
    assert_eq!(work.transforms(), [Affine::IDENTITY; 6]);
    assert_eq!(work.reaches(), [ReachStatus::Reached; 2]);
}
