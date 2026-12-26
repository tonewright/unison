//! Synthetic Take In comparisons and deliberate ambiguity handling.
use Role::{Body, Strand, Unknown};
use unison::{
    Bone, Choice, Gap, Reason, Rest, Skeleton,
    chains::{Comparison, Evidence, Kind, Limits, Mapping, Review, Role},
    intake::*,
};

const RULES: Rules = Rules {
    radius: 0.03,
    min_drop: 0.5,
    weights: Limits {
        min_mass: 1e-9,
        fork_mass: 1e-6,
        max_shared: 0.5,
    },
};
const NECK: Row = ("neck", None, 0., 1., Body(0));
const HEAD: Row = ("head", Some(0), 0., 1.25, Body(0));
const HAIR: Role = Strand(Kind::Hair);
type Row = (&'static str, Option<usize>, f64, f64, Role);
fn rig(input: &[Row]) -> (Skeleton, Vec<Evidence>) {
    let bones = input
        .iter()
        .map(|&(name, parent, x, z, _)| Bone {
            name: Some(name.into()),
            parent,
            rest: Some(Rest {
                head: [x, 0., z],
                basis: None,
            }),
        })
        .collect();
    let rows = input
        .iter()
        .map(|&(_, _, _, _, role)| Evidence {
            role,
            mass: 1.,
            shared: 0.,
        })
        .collect();
    (Skeleton::new(bones).unwrap(), rows)
}
fn run(src: &[Row], dst: &[Row], choices: &[Choice]) -> Resolution {
    let (a, rows) = rig(src);
    let (b, t) = rig(dst);
    Intake::new(&b, &t, RULES)
        .unwrap()
        .resolve(&a, &rows, choices)
        .unwrap()
}
fn hit(target: usize, method: Method) -> Decision {
    Decision::Match {
        target,
        method,
        distance: None,
    }
}

#[test]
fn original_role_controls_place_even_after_hair_inference() {
    let target = [
        NECK,
        HEAD,
        ("hair 1.1", Some(1), 0.25, 1.25, HAIR),
        ("hair 1.2", Some(2), 0.25, 1., HAIR),
    ];
    for (role, a, b) in [(HAIR, "hair 2.1", "hair 2.2"), (Unknown, "a", "b")] {
        let r = run(
            &[
                NECK,
                HEAD,
                (a, Some(1), 0.25, 1.25, role),
                (b, Some(2), 0.25, 1., role),
            ],
            &target,
            &[],
        );
        assert_eq!(r.proposals[0].kind, Some(Kind::Hair));
        assert!(matches!(r.proposals[0].mapping, Ok(Mapping::Swing { .. })));
        for i in [2, 3] {
            assert_eq!(
                r.rows[i],
                if role == HAIR {
                    Decision::Match {
                        target: i,
                        method: Method::Position,
                        distance: Some(0.),
                    }
                } else {
                    hit(i, Method::Swing)
                }
            );
        }
    }
}

#[test]
fn inherited_owner_is_the_actual_winner_even_with_reordered_parents() {
    let r = run(
        &[
            ("local", Some(1), 0., 1.01, Unknown),
            ("Cape", Some(2), 0.1, 1., Unknown),
            ("head", None, 0., 1.25, Body(0)),
            ("chest", Some(2), 0., 1.01, Body(0)),
        ],
        &[NECK, HEAD],
        &[],
    );
    assert_eq!(r.rows[0], hit(1, Method::Ancestor(2)));
    assert_eq!(r.rows[1], r.rows[0]);
    assert!(matches!(
        r.rows[3],
        Decision::Match {
            target: 0,
            method: Method::Position,
            ..
        }
    ));
}

#[test]
fn nearby_twist_and_distant_twist_retain_the_distance() {
    for x in [0.26, 0.31] {
        let r = run(
            &[NECK, HEAD, ("forearm twist 2.L", Some(1), x, 1., Body(0))],
            &[NECK, HEAD, ("forearm.L", Some(1), 0.25, 1., Body(0))],
            &[],
        );
        assert_eq!(
            r.rows[2],
            Decision::Match {
                target: 2,
                method: Method::Direct(Reason::NearestOnLimb),
                distance: Some(x - 0.25)
            }
        );
    }
}

#[test]
fn position_is_inclusive_sided_and_ties_block_inheritance() {
    let src = [
        NECK,
        ("wrist.L", Some(0), 0., 0., Body(0)),
        ("cape", Some(1), 0., 0., Unknown),
    ];
    let dst = [
        NECK,
        ("upper arm.R", Some(0), 0., 0., Body(0)),
        ("calf.L", Some(0), 0.03, 0., Body(0)),
        ("arm.L", Some(0), -0.03, 0., Body(0)),
    ];
    assert_eq!(
        run(&src, &dst[..3], &[]).rows[1],
        Decision::Match {
            target: 2,
            method: Method::Position,
            distance: Some(0.03)
        }
    );
    let r = run(&src, &dst, &[]);
    assert_eq!(r.rows[1], Decision::Review(Issue::Position(vec![2, 3])));
    assert_eq!(r.rows[2], Decision::Review(Issue::Gap(Gap::NoCandidate)));
    let r = run(
        &src,
        &dst,
        &[Choice::Pair {
            source: 1,
            target: 1,
        }],
    );
    assert_eq!(r.rows[1], hit(1, Method::Direct(Reason::Override)));
    let r = run(&src, &dst, &[Choice::Exclude(1)]);
    assert_eq!(r.rows[1], Decision::Excluded);
    assert_eq!(r.rows[2], Decision::Review(Issue::Gap(Gap::NoCandidate)));
}

#[test]
fn direct_and_swing_ties_are_never_resolved_by_position_or_parent() {
    let r = run(&[NECK, HEAD], &[NECK, HEAD, HEAD], &[]);
    assert_eq!(
        r.rows[1],
        Decision::Review(Issue::Direct(Reason::Exact, vec![1, 2]))
    );
    let hair = ("hair 1", Some(1), 0.2, 1.25, HAIR);
    let src = [
        NECK,
        HEAD,
        ("a", Some(1), 0.2, 1.25, Unknown),
        ("b", Some(2), 0.2, 1., Unknown),
    ];
    let r = run(&src, &[NECK, HEAD, hair, hair], &[]);
    assert_eq!(
        r.rows[2..],
        [
            Decision::Review(Issue::Chain(2)),
            Decision::Review(Issue::Chain(2))
        ]
    );
    assert_eq!(
        r.proposals[0].mapping,
        Err(Review::Tie(Comparison::Angle, vec![2, 3]))
    );
}

#[test]
fn target_masks_are_per_call_and_cloth_precedes_inheritance() {
    let (target, t) = rig(&[
        NECK,
        HEAD,
        ("cloth 1", Some(1), 0.2, 1., Strand(Kind::Cloth)),
    ]);
    let (a, rows) = rig(&[
        NECK,
        HEAD,
        ("cloth 2", Some(1), 0.25, 1., Strand(Kind::Cloth)),
        ("reserved", Some(1), 0., 1., Body(0)),
    ]);
    let intake = Intake::new(&target, &t, RULES).unwrap();
    let r = intake
        .resolve(
            &a,
            &rows,
            &[Choice::Pair {
                source: 3,
                target: 2,
            }],
        )
        .unwrap();
    assert_eq!(r.rows[2], hit(1, Method::Ancestor(1)));
    assert_eq!(
        intake.resolve(&a, &rows, &[]).unwrap().rows[2],
        hit(2, Method::Cloth)
    );
}

#[test]
fn incomplete_evidence_and_bad_inputs_are_reported() {
    let source = Skeleton::new(vec![Bone::named("spine")]).unwrap();
    let (target, t) = rig(&[NECK]);
    let intake = Intake::new(&target, &t, RULES).unwrap();
    assert_eq!(
        intake.resolve(&source, &t, &[]).unwrap().rows[0],
        Decision::Review(Issue::Gap(Gap::MissingHead))
    );
    assert!(intake.resolve(&source, &[], &[]).is_err());
    assert!(
        Intake::new(
            &target,
            &t,
            Rules {
                radius: f64::NAN,
                ..RULES
            }
        )
        .is_err()
    );
    assert!(
        Intake::new(
            &target,
            &t,
            Rules {
                min_drop: 1.1,
                ..RULES
            }
        )
        .is_err()
    );
}
