//! Cross-rig labels that need more evidence than identical text.
use unison::{
    Bone, Choice, Gap, Matcher, Outcome, Reason, Rest, Skeleton, Twists,
    chains::{Evidence, Limits, Role},
    intake::{Decision, Intake, Rules},
    naming::profiles,
};

fn rig(names: &[&str]) -> Skeleton {
    Skeleton::new(
        names
            .iter()
            .enumerate()
            .map(|(i, name)| Bone {
                parent: i.checked_sub(1),
                rest: Some(Rest {
                    head: [0., 0., 1.],
                    basis: None,
                }),
                ..Bone::named(*name)
            })
            .collect(),
    )
    .unwrap()
}

const RULES: Rules = Rules {
    radius: 0.01,
    min_drop: 0.5,
    weights: Limits {
        min_mass: 0.,
        fork_mass: 0.,
        max_shared: 0.5,
    },
};
const BODY: Evidence = Evidence {
    role: Role::Body(1),
    mass: 1.,
    shared: 0.,
};

#[test]
fn local_numbers_never_authorize_direct_matches() {
    let names = [
        "hair 3.2.L",
        "skirt 23.1.R",
        "cloth 7.1",
        "face 1.1",
        "hair 3.2.L",
    ];
    let raw = rig(&names);
    for p in [profiles::default(), profiles::legacy()] {
        let a = p.analyze(&raw);
        let b = p.analyze(&rig(&[
            "face 1.1",
            "hair 3.2.L",
            "cloth 7.1",
            "skirt 23.1.R",
        ]));
        let matcher = Matcher::from_named(&b).with_hierarchy();
        let outcomes = matcher.correspond_named(&a, &[], Twists::Defer).unwrap();
        assert!(
            outcomes
                .iter()
                .all(|r| matches!(r, Outcome::Unresolved { .. })),
            "{outcomes:?}"
        );
        let manual = matcher
            .correspond_named(
                &a,
                &[
                    Choice::Pair {
                        source: 0,
                        target: 1,
                    },
                    Choice::Pair {
                        source: 4,
                        target: 1,
                    },
                    Choice::Exclude(3),
                ],
                Twists::Defer,
            )
            .unwrap();
        assert_eq!(
            manual[0],
            Outcome::Matched {
                target: 1,
                reason: Reason::Override
            }
        );
        assert_eq!(manual[4], manual[0]);
        assert_eq!(manual[3], Outcome::Excluded);
    }
    let literal = profiles::literal().analyze(&raw);
    assert_eq!(
        Matcher::new(&literal)
            .correspond(&literal, &[], Twists::Defer)
            .unwrap()[0],
        Outcome::Ambiguous {
            reason: Reason::Exact,
            candidates: vec![0, 4]
        }
    );
    assert_eq!(
        Matcher::new(&raw)
            .correspond(&raw, &[], Twists::Defer)
            .unwrap()[0],
        Outcome::Unresolved {
            gap: Gap::Chain,
            ancestor: None
        }
    );
}

#[test]
fn incomplete_twists_and_legacy_local_labels_require_a_decision() {
    use unison::naming::{NameReview, RenameIssue};
    for (p, label) in [
        (profiles::default(), "thigh twist.L"),
        (profiles::default(), "calf twist"),
        (profiles::legacy(), "asset:DEF-face 1.2"),
        (profiles::legacy(), "Face.2.3"),
    ] {
        let mut bones = rig(&["hips", label]).bones().to_vec();
        bones[1].rest.as_mut().unwrap().head[0] = 0.5;
        let named = p.analyze_owned(Skeleton::new(bones).unwrap());
        let intake = Intake::new(&named, &[BODY; 2], RULES).unwrap();
        let decision = intake.resolve(&named, &[BODY; 2], &[]).unwrap();
        assert!(
            matches!(decision.rows[1], Decision::Review(_)),
            "{label} {:?}",
            decision.rows[1]
        );
        let row = &named.rows()[1];
        assert_eq!(row.review, Some(NameReview::UnsupportedForm), "{label}");
        assert_eq!(p.translate(row), Err(RenameIssue::UnsupportedForm));
        let manual = intake
            .resolve(
                &named,
                &[BODY; 2],
                &[Choice::Pair {
                    source: 1,
                    target: 0,
                }],
            )
            .unwrap();
        assert!(matches!(manual.rows[1], Decision::Match { target: 0, .. }));
    }
}

#[test]
fn single_row_gaps_distinguish_legacy_import_from_plain_matching() {
    for (label, plain, profiled) in [
        ("hair 3.2.L", Gap::Chain, Gap::Chain),
        ("face 1.1", Gap::Chain, Gap::NoCandidate),
        ("thigh twist 1.L", Gap::Twist, Gap::Twist),
    ] {
        let raw = rig(&[label]);
        let check = |r: &Skeleton, gap| {
            assert_eq!(
                Matcher::new(r).correspond(r, &[], Twists::Defer).unwrap(),
                [Outcome::Unresolved {
                    gap,
                    ancestor: None
                }],
                "{label}"
            );
        };
        check(&raw, plain);
        for p in [profiles::default(), profiles::legacy()] {
            check(&p.analyze(&raw), profiled);
        }
    }
}

#[test]
fn review_rows_cannot_fall_back_to_position_or_an_ancestor() {
    let rig = profiles::default().analyze_owned(rig(&[
        "hips",
        "face 1.1",
        "hair -1.2.L",
        "upper arm twist 1 2",
        "face 1.1",
    ]));
    let intake = Intake::new(&rig, &[BODY; 5], RULES).unwrap();
    let prepared = intake.prepare(&rig, &[]).unwrap();
    assert_eq!(prepared.representatives(), [0, 1, 2, 3, 4]);
    let result = prepared.resolve(&[BODY; 5]).unwrap();
    assert!(matches!(result.rows[0], Decision::Match { target: 0, .. }));
    for row in &result.rows[1..] {
        assert!(matches!(row, Decision::Review(_)), "{row:?}");
    }
}

#[test]
fn lower_limb_twists_defer_even_with_an_exact_target() {
    for p in [profiles::default(), profiles::legacy()] {
        let r = p.analyze_owned(rig(&[
            "calf twist 1.R",
            "thigh twist 3.L",
            "thigh.L",
            "calf.R",
        ]));
        let m = Matcher::from_named(&r);
        let rows = m.correspond_named(&r, &[], Twists::Defer).unwrap();
        assert!(rows[..2].iter().all(|r| matches!(
            r,
            Outcome::Unresolved {
                gap: Gap::Twist,
                ..
            }
        )));
        let rows = m.correspond_named(&r, &[], Twists::Limb).unwrap();
        assert_eq!(
            rows[0],
            Outcome::Matched {
                target: 3,
                reason: Reason::Limb
            }
        );
        assert_eq!(
            rows[1],
            Outcome::Matched {
                target: 2,
                reason: Reason::Limb
            }
        );
    }
}

#[test]
fn separate_anchors_keep_their_strands_even_when_addresses_repeat() {
    use unison::chains::{Chains, Kind, Status};
    let mut bones = rig(&["hair 3.2.L", "hips", "hair 3.1.L", "hair 3.1.L", "head"])
        .bones()
        .to_vec();
    for (bone, parent) in bones
        .iter_mut()
        .zip([Some(2), None, Some(1), Some(4), None])
    {
        bone.parent = parent;
    }
    let rig = profiles::default().analyze_owned(Skeleton::new(bones).unwrap());
    let unknown = Evidence {
        role: Role::Unknown,
        ..BODY
    };
    let rows = [unknown, BODY, unknown, unknown, BODY];
    let chains = Chains::analyze(&rig, &rows, RULES.weights).unwrap();
    assert_eq!(chains.groups().len(), 2);
    assert_eq!(chains.groups()[0].anchor, Some(1));
    assert_eq!(chains.groups()[0].members, [2, 0]);
    assert_eq!(chains.groups()[1].anchor, Some(4));
    assert!(
        chains
            .groups()
            .iter()
            .all(|g| g.kind == Some(Kind::Hair) && g.status == Status::Free)
    );
    let intake = Intake::new(&rig, &rows, RULES).unwrap();
    assert_eq!(
        intake.prepare(&rig, &[]).unwrap().representatives(),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn separate_pelvis_and_neck_segments_never_collapse_during_intake() {
    for p in [profiles::default(), profiles::legacy()] {
        let a = p.analyze_owned(rig(&["hips", "pelvis", "neck", "neck 2", "knee back.L"]));
        let b = p.analyze_owned(rig(&["neck", "hips", "knee front.L"]));
        let direct = Matcher::from_named(&b)
            .correspond_named(&a, &[], Twists::Defer)
            .unwrap();
        assert_eq!(direct[0].structural_target(), Some(1));
        assert_eq!(direct[2].structural_target(), Some(0));
        let intake = Intake::new(&b, &[BODY; 3], RULES).unwrap();
        let prep = intake.prepare(&a, &[]).unwrap();
        assert_eq!(prep.representatives(), [0, 1, 2, 3, 4]);
        let result = prep.resolve(&[BODY; 5]).unwrap();
        for i in [1, 3, 4] {
            assert_eq!(direct[i].structural_target(), None);
            assert!(matches!(result.rows[i], Decision::Review(_)));
        }
        let override_rows = Matcher::new(&b)
            .correspond(
                &a,
                &[Choice::Pair {
                    source: 3,
                    target: 0,
                }],
                Twists::Defer,
            )
            .unwrap();
        assert_eq!(
            override_rows[3],
            Outcome::Matched {
                target: 0,
                reason: Reason::Override
            }
        );
        let same = Matcher::new(&a).correspond(&a, &[], Twists::Defer).unwrap();
        assert!(
            same.iter()
                .enumerate()
                .all(|(i, r)| r.structural_target() == Some(i))
        );
    }
    let plain = Matcher::new(&rig(&["neck", "hips"]))
        .correspond(&rig(&["neck 2", "pelvis"]), &[], Twists::Defer)
        .unwrap();
    assert_eq!(
        plain[0],
        Outcome::Matched {
            target: 0,
            reason: Reason::Segment
        }
    );
    assert_eq!(
        plain[1],
        Outcome::Matched {
            target: 1,
            reason: Reason::Alias
        }
    );
}

#[test]
fn review_reasons_distinguish_malformed_and_manual_only_groups() {
    use unison::naming::NameReview;
    for p in [profiles::default(), profiles::legacy()] {
        for label in [
            "upper arm twist 1",
            "upper arm twist 1 2",
            "calf twist 0.L",
            "neck 0",
            "knee helper 0.L",
            "cloth 1.0.L",
        ] {
            let row = p.analyze_label(label);
            assert_eq!(row.review, Some(NameReview::UnsupportedForm), "{label}");
            assert!(row.blocked());
        }
        assert_eq!(
            p.analyze_label("face 8.3.L").review,
            Some(NameReview::LocalGroup)
        );
    }
    assert_eq!(
        profiles::rigify().analyze_label("MCH-arm.L").review,
        Some(NameReview::Protected)
    );
}

#[test]
fn lower_twists_require_evidence_and_helper_drivers_keep_weight_shares() {
    use unison::pose::{Binding, bindings};
    let p = profiles::default();
    let a = p.analyze_owned(rig(&[
        "thigh.L",
        "thigh twist 2.L",
        "knee front.L",
        "calf.L",
    ]));
    let b = p.analyze_owned(rig(&["thigh twist 1.L", "thigh.L", "thigh twist 2.R"]));
    let policy = Twists::Nearest {
        same_name_within: 0.,
    };
    let rows = Matcher::new(&b).correspond(&a, &[], policy).unwrap();
    assert_eq!(
        rows[1],
        Outcome::Ambiguous {
            reason: Reason::NearestOnLimb,
            candidates: vec![0, 1]
        }
    );
    let missing = p.analyze_owned(Skeleton::new(vec![Bone::named("thigh twist 2.L")]).unwrap());
    assert_eq!(
        Matcher::new(&missing).correspond(&a, &[], policy).unwrap()[1],
        Outcome::Unresolved {
            gap: Gap::MissingHead,
            ancestor: None
        }
    );
    let drivers = bindings(
        &a,
        &[Some(0), None, None, Some(1)],
        &[Role::Body(0); 4],
        |_, j| Some(if j == 0 { 3. } else { 1. }),
    )
    .unwrap();
    assert_eq!(drivers[1], Binding::Twist { below: 3 });
    assert_eq!(
        drivers[2],
        Binding::Helper {
            below: 3,
            share: 0.25
        }
    );
}
