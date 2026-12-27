//! Synthetic named rigs through matching, weighted intake and pose setup.
use unison::{
    Bone, Choice, Gap, Matcher, Outcome, Reason, Rest, Skeleton, Twists,
    chains::{Chains, Evidence, Kind, Limits, Role},
    intake::{Decision, Intake, Issue, Rules, centered},
    naming::{BoneRule, CompiledProfile, NamingProfile, profiles},
    pose::{Binding, Fit, align, bindings, limbs},
};

fn studio() -> CompiledProfile {
    let mut p = NamingProfile::builder("studio")
        .sides("G", "D")
        .sided_format("{side}:{name}")
        .bone("upper_arm", "A")
        .alias("upper_arm", "Arm")
        .bone("forearm", "B")
        .bone("hand", "C")
        .bone("wing", "Amb")
        .bone("tail", "Amb")
        .rule(
            "rotation",
            BoneRule {
                twist_of: Some("upper_arm".into()),
                numbered: true,
                ..BoneRule::new("T")
            },
        )
        .rule(
            "curl",
            BoneRule {
                chain: Some(Kind::Hair),
                numbered: true,
                ..BoneRule::new("Hair")
            },
        );
    p.format.numbered = Some("{side}:{name}{index}".into());
    p.protected_prefixes.push("CTRL".into());
    p.compile().unwrap()
}
fn rig(rows: &[(&str, Option<usize>, f64)]) -> Skeleton {
    Skeleton::new(
        rows.iter()
            .map(|&(s, parent, x)| Bone {
                name: Some(s.into()),
                parent,
                rest: Some(Rest {
                    head: [x, 0., 1.],
                    basis: None,
                }),
            })
            .collect(),
    )
    .unwrap()
}
const LIMITS: Limits = Limits {
    min_mass: 0.,
    fork_mass: 0.,
    max_shared: 0.5,
};
const RULES: Rules = Rules {
    radius: 0.1,
    min_drop: 0.5,
    weights: LIMITS,
};
const BODY: Evidence = Evidence {
    role: Role::Body(0),
    mass: 1.,
    shared: 0.,
};

#[test]
fn reordered_arm_preserves_indices_twists_and_pose_landmarks() {
    let a = studio().analyze(&rig(&[
        ("G:C", Some(3), 3.),
        ("G:T1", Some(2), 1.25),
        ("G:A", None, 1.),
        ("G:B", Some(1), 2.),
    ]));
    let b = profiles::mixamo().analyze(&rig(&[
        ("mixamorig:LeftArm", None, 1.),
        ("mixamorig:LeftForeArm", Some(0), 2.),
        ("mixamorig:LeftHand", Some(1), 3.),
    ]));
    let matcher = Matcher::from_named(&b);
    let rows = matcher.correspond_named(&a, &[], Twists::Defer).unwrap();
    assert_eq!(
        rows[1],
        Outcome::Unresolved {
            gap: Gap::Twist,
            ancestor: Some(2)
        }
    );
    let holders = rows
        .iter()
        .map(Outcome::structural_target)
        .collect::<Vec<_>>();
    assert_eq!(holders, [Some(2), None, Some(0), Some(1)]);
    assert_eq!(
        matcher.correspond(&a, &[], Twists::Limb).unwrap()[1],
        Outcome::Matched {
            target: 0,
            reason: Reason::Limb
        }
    );
    let drivers = bindings(&a, &holders, &[Role::Body(0); 4], |_, _| Some(1.)).unwrap();
    assert_eq!(drivers[1], Binding::Twist { below: 3 });
    let aligned = align(&a, &b, &drivers, Fit::Preserve).unwrap();
    assert_eq!(aligned.rig.name_row(3), a.name_row(3));
    let found = limbs(&aligned.rig, &drivers).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].root, found[0].middle, found[0].end), (2, 3, 0));
    let targets = studio().analyze(&rig(&[("G:T1", None, 1.25), ("D:T1", None, 1.25)]));
    assert_eq!(
        Matcher::new(&targets)
            .correspond(
                &a,
                &[],
                Twists::Nearest {
                    same_name_within: 0.
                }
            )
            .unwrap()[1],
        Outcome::Matched {
            target: 0,
            reason: Reason::NearbyTwist
        }
    );
}

#[test]
fn declared_strands_and_controls_survive_preparation() {
    let p = studio();
    let a = p.analyze(&rig(&[
        ("G:A", None, 1.),
        ("G:Hair1", Some(0), 1.),
        ("G:Hair2", Some(1), 1.),
        ("CTRL_arm", Some(0), 1.),
        ("G:Amb", Some(0), 1.),
    ]));
    let unknown = Evidence {
        role: Role::Unknown,
        ..BODY
    };
    let rows = [BODY, unknown, unknown, BODY, BODY];
    let groups = Chains::analyze(&a, &rows, LIMITS).unwrap();
    assert_eq!(groups.groups().len(), 1);
    assert_eq!(groups.groups()[0].kind, Some(Kind::Hair));
    assert_eq!(groups.groups()[0].members, [1, 2]);
    let direct = Matcher::new(&a).correspond(&a, &[], Twists::Defer).unwrap();
    assert_eq!(
        direct[1],
        Outcome::Unresolved {
            gap: Gap::Chain,
            ancestor: Some(0)
        }
    );
    let intake = Intake::new(&a, &rows, RULES).unwrap();
    let prep = intake.prepare(&a, &[]).unwrap();
    let measured = prep
        .evidence(
            &[
                Role::Body(0),
                Role::Unknown,
                Role::Unknown,
                Role::Unknown,
                Role::Unknown,
            ],
            &[1.; 5],
            |i, _| {
                assert!(i < 3);
                Some(0.)
            },
        )
        .unwrap();
    assert_eq!(measured[1].role, Role::Strand(Kind::Hair));
    assert_eq!(measured[3].role, Role::Protected);
    let result = prep.resolve(&measured).unwrap();
    for i in [3, 4] {
        assert_eq!(
            result.rows[i],
            Decision::Review(Issue::Gap(Gap::NoCandidate))
        )
    }
    let manual = intake
        .resolve(
            &a,
            &rows,
            &[
                Choice::Pair {
                    source: 4,
                    target: 3,
                },
                Choice::Exclude(3),
            ],
        )
        .unwrap();
    assert_eq!(manual.rows[3], Decision::Excluded);
    assert!(matches!(manual.rows[4], Decision::Match { target: 3, .. }));
}

#[test]
fn symmetric_rest_and_duplicate_folding_keep_semantics() {
    let p = studio();
    let a = p.analyze(&rig(&[
        ("G:A", None, 2.),
        ("D:A", None, -1.),
        ("CTRL", None, 4.),
    ]));
    let centered = centered(&a, &[Role::Body(0); 3]).unwrap();
    assert_eq!(centered.bones()[2].rest.unwrap().head[0], 4.);
    assert_eq!(centered.name_row(0), a.name_row(0));
    let b = p.analyze(&rig(&[("G:Arm", Some(1), 2.), ("G:A", None, 2.)]));
    let intake = Intake::new(&centered, &[BODY; 3], RULES).unwrap();
    let prep = intake.prepare(&b, &[]).unwrap();
    assert_eq!(prep.representatives(), [1, 1]);
    assert_eq!(prep.skeleton().name_row(0), b.name_row(0));
    assert_eq!(prep.holders().collect::<Vec<_>>(), [None, Some(0)]);
}

#[test]
fn profile_ties_use_hierarchy_only_for_unambiguous_meanings() {
    let p = studio();
    let a = p.analyze(&rig(&[
        ("G:C", Some(1), 0.),
        ("G:A", None, 0.),
        ("G:C", Some(3), 0.),
        ("G:Amb", Some(1), 0.),
    ]));
    let b = profiles::mixamo().analyze(&rig(&[
        ("mixamorig:LeftHand", None, 0.),
        ("mixamorig:LeftArm", None, 0.),
        ("mixamorig:LeftHand", Some(1), 0.),
    ]));
    let rows = Matcher::from_named(&b)
        .with_hierarchy()
        .correspond_named(&a, &[], Twists::Defer)
        .unwrap();
    assert_eq!(
        rows[0],
        Outcome::Matched {
            target: 2,
            reason: Reason::Hierarchy
        }
    );
    assert_eq!(
        rows[2],
        Outcome::Ambiguous {
            candidates: vec![0, 2],
            reason: Reason::Alias
        }
    );
    assert_eq!(
        rows[3],
        Outcome::Unresolved {
            gap: Gap::NoCandidate,
            ancestor: None
        }
    );
}

#[test]
fn positions_skip_reserved_targets_and_use_profile_side_markers() {
    let p = studio();
    let source = p.analyze(&rig(&[("G:A", None, 0.)]));
    let target = p.analyze(&rig(&[
        ("CTRL", None, 0.),
        ("D:B", None, 0.),
        ("G:C", None, 0.05),
        ("G:Amb", None, 0.),
    ]));
    let result = Intake::new(&target, &[BODY; 4], RULES)
        .unwrap()
        .resolve(&source, &[BODY], &[])
        .unwrap();
    assert!(matches!(
        result.rows[0],
        Decision::Match {
            target: 2,
            method: unison::intake::Method::Position,
            ..
        }
    ));
}

#[test]
fn side_pairs_use_segment_and_role_as_distinct_fields() {
    let p = NamingProfile::builder("p")
        .bone("joint_1", "A")
        .rule(
            "joint",
            BoneRule {
                numbered: true,
                ..BoneRule::new("B")
            },
        )
        .compile()
        .unwrap();
    let a = p.analyze(&rig(&[
        ("A.L", None, 2.),
        ("B 1.R", None, -1.),
        ("Center", None, 5.),
    ]));
    assert_eq!(&centered(&a, &[Role::Body(0); 3]).unwrap(), &*a);
}

#[test]
fn the_same_twist_role_must_refer_to_the_same_limb() {
    let source = studio().analyze_owned(rig(&[("G:T1", None, 0.)]));
    let target = rig(&[("G:T1", None, 0.), ("G:A", None, 1.)]);
    let policy = Twists::Nearest {
        same_name_within: 0.1,
    };
    for limb in [None, Some("forearm")] {
        let mut profile = studio().definition().clone();
        profile.bones.get_mut("rotation").unwrap().twist_of = limb.map(str::to_owned);
        let other = profile.compile().unwrap().analyze(&target);
        let matcher = Matcher::from_named(&other);
        assert_eq!(
            matcher.correspond_named(&source, &[], policy).unwrap(),
            [Outcome::Matched {
                target: 1,
                reason: Reason::NearestOnLimb
            }]
        );
        if limb.is_none() {
            assert_eq!(
                Matcher::new(&source)
                    .correspond(&other, &[], Twists::Defer)
                    .unwrap()[0],
                Outcome::Unresolved {
                    gap: Gap::NoCandidate,
                    ancestor: None
                }
            );
        }
        let manual = matcher
            .correspond(
                &source,
                &[Choice::Pair {
                    source: 0,
                    target: 0,
                }],
                Twists::Defer,
            )
            .unwrap();
        assert_eq!(
            manual,
            [Outcome::Matched {
                target: 0,
                reason: Reason::Override
            }]
        );
    }
    let same = studio().analyze(&target);
    assert_eq!(
        Matcher::new(&same)
            .correspond(&source, &[], policy)
            .unwrap(),
        [Outcome::Matched {
            target: 0,
            reason: Reason::NearbyTwist
        }]
    );
}
