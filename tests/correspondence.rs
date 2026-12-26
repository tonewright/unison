//! Synthetic lookups and policy boundaries, independent of host formats.

use unison::{Bone, Choice::*, Gap, MatchError, Matcher, Outcome, Reason, Rest, Skeleton, Twists};

fn rig(names: &[&str]) -> Skeleton {
    Skeleton::new(names.iter().copied().map(Bone::named).collect()).unwrap()
}

fn matched(target: usize, reason: Reason) -> Outcome {
    Outcome::Matched { target, reason }
}

fn ambiguous(candidates: &[usize], reason: Reason) -> Outcome {
    Outcome::Ambiguous {
        candidates: candidates.to_vec(),
        reason,
    }
}

fn gap(gap: Gap) -> Outcome {
    Outcome::Unresolved {
        gap,
        ancestor: None,
    }
}

#[test]
fn reordered_aliases_and_duplicate_source_rows_preserve_both_skeletons() {
    let source = rig(&[
        "左足D",
        "右足",
        "下半身",
        "thigh.L",
        "thigh.L",
        "足_L",
        "Leg_r",
    ]);
    let target = rig(&["hips", "thigh.R", "thigh.L"]);
    let before = (source.clone(), target.clone());
    let matcher = Matcher::new(&target);
    let expected = [
        matched(2, Reason::Alias),
        matched(1, Reason::Alias),
        matched(0, Reason::Alias),
        matched(2, Reason::Exact),
        matched(2, Reason::Exact),
        matched(2, Reason::Alias),
        matched(1, Reason::Alias),
    ];
    for _ in 0..2 {
        assert_eq!(
            matcher.correspond(&source, &[], Twists::Defer).unwrap(),
            expected
        );
    }
    assert_eq!((source, target), before);
}

#[test]
fn protect_canonical_thumb_numbers_and_do_not_guess_a_side() {
    let source = rig(&[
        "右親指０",
        "thumb 1.R",
        "thumb1.R",
        "Upper Body2",
        "左頭",
        "足",
        "左足",
        "左足.R",
    ]);
    let target = rig(&["thumb 1.R", "thumb 2.R", "spine 2", "head", "thigh.R"]);
    let rows = Matcher::new(&target)
        .correspond(&source, &[], Twists::Defer)
        .unwrap();
    assert_eq!(
        rows[..4],
        [
            matched(0, Reason::Alias),
            matched(0, Reason::Exact),
            matched(1, Reason::Alias),
            matched(2, Reason::Alias)
        ]
    );
    assert!(rows[4..].iter().all(|r| r == &gap(Gap::NoCandidate)));
}

#[test]
fn literal_beats_alias_but_equal_evidence_stays_ambiguous() {
    let source = rig(&["左足", "Leg_L", "root", "neck 2", "socket 2"]);
    let target = rig(&["thigh.L", "root", "左足", "root", "neck", "socket"]);
    assert_eq!(
        Matcher::new(&target)
            .correspond(&source, &[], Twists::Defer)
            .unwrap(),
        [
            matched(2, Reason::Exact),
            ambiguous(&[0, 2], Reason::Alias),
            ambiguous(&[1, 3], Reason::Exact),
            matched(4, Reason::Segment),
            gap(Gap::NoCandidate)
        ]
    );
}

#[test]
fn choices_are_per_source_even_with_duplicate_names() {
    let source = rig(&["head", "head", "head", ""]);
    let target = rig(&["head", "neck"]);
    let choices = [
        Pair {
            source: 0,
            target: 1,
        },
        Exclude(1),
        Pair {
            source: 3,
            target: 0,
        },
    ];
    assert_eq!(
        Matcher::new(&target)
            .correspond(&source, &choices, Twists::Defer)
            .unwrap(),
        [
            matched(1, Reason::Override),
            Outcome::Excluded,
            matched(0, Reason::Exact),
            matched(0, Reason::Override)
        ]
    );
}

#[test]
fn invalid_choices_do_not_leak_into_the_next_call() {
    let source = rig(&["head"]);
    let target = rig(&["head"]);
    let matcher = Matcher::new(&target);
    let run = |choices: &[unison::Choice]| matcher.correspond(&source, choices, Twists::Defer);
    assert_eq!(run(&[Exclude(1)]), Err(MatchError::InvalidSource(1)));
    assert_eq!(
        run(&[Pair {
            source: 0,
            target: 1
        }]),
        Err(MatchError::InvalidTarget(1))
    );
    assert_eq!(
        run(&[
            Exclude(0),
            Pair {
                source: 0,
                target: 0
            }
        ]),
        Err(MatchError::RepeatedSource(0))
    );
    for same_name_within in [f64::NAN, -1., f64::INFINITY] {
        assert_eq!(
            matcher.correspond(&source, &[], Twists::Nearest { same_name_within }),
            Err(MatchError::InvalidRadius)
        );
    }
    assert_eq!(run(&[]).unwrap(), [matched(0, Reason::Exact)]);
}

#[test]
fn ancestor_hint_respects_exclusion_and_ambiguity_even_when_parent_follows_child() {
    let mut bones = vec![
        Bone::default(),
        Bone::named("hair 1.1"),
        Bone::named("root"),
        Bone::named("tie"),
        Bone::named(" "),
        Bone::named("head"),
        Bone::default(),
    ];
    for (i, p) in [(0, 1), (1, 2), (3, 2), (4, 3), (5, 2), (6, 5)] {
        bones[i].parent = Some(p);
    }
    let source = Skeleton::new(bones).unwrap();
    let target = rig(&["hair 1.1", "root", "tie", "tie", "head", " "]);
    let rows = Matcher::new(&target)
        .correspond(&source, &[Exclude(5)], Twists::Defer)
        .unwrap();
    assert_eq!(
        rows,
        [
            Outcome::Unresolved {
                gap: Gap::Unnamed,
                ancestor: Some(2)
            },
            Outcome::Unresolved {
                gap: Gap::Chain,
                ancestor: Some(2)
            },
            matched(1, Reason::Exact),
            ambiguous(&[2, 3], Reason::Exact),
            gap(Gap::Unnamed),
            Outcome::Excluded,
            gap(Gap::Unnamed)
        ]
    );
}

fn at(name: &str, x: f64) -> Bone {
    Bone {
        rest: Some(Rest {
            head: [x, 0., 0.],
            basis: None,
        }),
        ..Bone::named(name)
    }
}

#[test]
fn twists_can_defer_or_use_only_the_sided_limb() {
    let source = rig(&["腕捩1.L", "forearm twist 2.R"]);
    let target = rig(&[
        "upper arm.R",
        "upper arm.L",
        "forearm twist 2.R",
        "forearm.R",
    ]);
    let matcher = Matcher::new(&target);
    assert_eq!(
        matcher.correspond(&source, &[], Twists::Defer).unwrap(),
        [gap(Gap::Twist), gap(Gap::Twist)]
    );
    assert_eq!(
        matcher.correspond(&source, &[], Twists::Limb).unwrap(),
        [matched(1, Reason::Limb), matched(3, Reason::Limb)]
    );
}

#[test]
fn twist_prefers_its_word_in_radius_then_nearest_on_same_limb_only() {
    let source = Skeleton::new(vec![at("左手捩１", 0.)]).unwrap();
    let target = Skeleton::new(vec![
        at("forearm.L", 0.5),
        at("forearm twist 1.R", 0.),
        at("hand.L", 0.),
        at("forearm twist 1.L", 0.25),
        at("forearm twist 3.L", 0.125),
    ])
    .unwrap();
    let matcher = Matcher::new(&target);
    let run = |same_name_within| {
        matcher
            .correspond(&source, &[], Twists::Nearest { same_name_within })
            .unwrap()
    };
    assert_eq!(run(0.25), [matched(3, Reason::NearbyTwist)]);
    assert_eq!(run(0.), [matched(4, Reason::NearestOnLimb)]);
}

#[test]
fn unchanged_names_do_not_freeze_a_positional_twist_choice() {
    let twist = "forearm twist 1.L";
    let source = |bone| {
        Skeleton::new(vec![
            Bone {
                parent: Some(1),
                ..bone
            },
            Bone::named("forearm.L"),
        ])
        .unwrap()
    };
    let target = |x| {
        Skeleton::new(vec![
            at("forearm twist 2.L", 0.125),
            at(twist, x),
            at("forearm.L", 0.0),
        ])
        .unwrap()
    };
    let donor = source(at(twist, 0.25));
    let nearest = Twists::Nearest {
        same_name_within: 0.03125,
    };
    let limb = matched(2, Reason::Exact);
    assert_eq!(
        Matcher::new(&target(0.25))
            .correspond(&donor, &[], nearest)
            .unwrap(),
        [matched(1, Reason::NearbyTwist), limb.clone()]
    );

    let changed = target(0.5);
    let lookup = Matcher::new(&changed);
    assert_eq!(
        lookup.correspond(&donor, &[], nearest).unwrap(),
        [matched(0, Reason::NearestOnLimb), limb.clone()]
    );
    let missing = source(Bone::named(twist));
    for (mode, gap) in [(nearest, Gap::MissingHead), (Twists::Defer, Gap::Twist)] {
        assert_eq!(
            lookup.correspond(&missing, &[], mode).unwrap(),
            [
                Outcome::Unresolved {
                    gap,
                    ancestor: Some(1)
                },
                limb.clone()
            ]
        );
    }
    assert_eq!(
        lookup.correspond(&missing, &[], Twists::Limb).unwrap(),
        [matched(2, Reason::Limb), limb.clone()]
    );
    let pair = Pair {
        source: 0,
        target: 1,
    };
    assert_eq!(
        lookup.correspond(&missing, &[pair], nearest).unwrap(),
        [matched(1, Reason::Override), limb]
    );
}

#[test]
fn ties_and_missing_evidence_never_choose_by_order() {
    let source = Skeleton::new(vec![at("forearm twist 1.L", 0.)]).unwrap();
    let run = |bones| {
        let target = Skeleton::new(bones).unwrap();
        Matcher::new(&target)
            .correspond(
                &source,
                &[],
                Twists::Nearest {
                    same_name_within: 0.,
                },
            )
            .unwrap()
    };
    let a = at("forearm.L", -1.);
    let b = at("forearm twist 2.L", 1.);
    for pair in [vec![a.clone(), b.clone()], vec![b, a.clone()]] {
        assert_eq!(run(pair), [ambiguous(&[0, 1], Reason::NearestOnLimb)]);
    }
    assert_eq!(
        run(vec![a, Bone::named("forearm twist 2.L")]),
        [gap(Gap::MissingHead)]
    );
    assert_eq!(
        run(vec![at("forearm twist 1.L", 0.); 2]),
        [ambiguous(&[0, 1], Reason::NearbyTwist)]
    );
}

#[test]
fn positional_matching_keeps_the_side_and_reports_overflow() {
    let mode = Twists::Nearest {
        same_name_within: 0.125,
    };
    let source = Skeleton::new(vec![at("thigh twist 5_r", f64::MAX)]).unwrap();
    let target = Skeleton::new(vec![at("thigh.R", -f64::MAX), at("thigh", f64::MAX)]).unwrap();
    assert_eq!(
        Matcher::new(&target)
            .correspond(&source, &[], mode)
            .unwrap(),
        [gap(Gap::DistanceOverflow)]
    );
}

#[test]
fn empty_inputs_have_no_implicit_root() {
    let target = rig(&[]);
    let matcher = Matcher::new(&target);
    assert!(
        matcher
            .correspond(&target, &[], Twists::Defer)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        matcher
            .correspond(&rig(&["root"]), &[], Twists::Defer)
            .unwrap(),
        [gap(Gap::NoCandidate)]
    );
}

#[test]
fn same_twist_radius_uses_normalized_side_even_outside_the_alias_table() {
    let source = Skeleton::new(vec![at("thigh twist 5_r", 0.)]).unwrap();
    let target = Skeleton::new(vec![at("thigh.R", 0.), at("thigh twist 5.R", 0.125)]).unwrap();
    let mode = Twists::Nearest {
        same_name_within: 0.125,
    };
    assert_eq!(
        Matcher::new(&target)
            .correspond(&source, &[], mode)
            .unwrap(),
        [matched(1, Reason::NearbyTwist)]
    );
}

#[test]
fn literal_fast_path_preserves_local_labels_twist_policy_and_alias_reasons() {
    let src = rig(&[
        "hair 1.1",
        "腕捩1.L",
        "forearm twist 1.L",
        "upper arm.L",
        "thigh.L",
        "thigh.R",
    ]);
    let dst = rig(&[
        "hair 1.1",
        "腕捩1.L",
        "forearm twist 1.L",
        "左腕",
        "thigh.L",
        "thigh.R",
    ]);
    let lookup = Matcher::new(&dst);
    let mut expected = [
        gap(Gap::Chain),
        gap(Gap::Twist),
        gap(Gap::Twist),
        matched(3, Reason::Alias),
        matched(4, Reason::Exact),
        matched(5, Reason::Exact),
    ];
    assert_eq!(
        lookup.correspond(&src, &[], Twists::Defer).unwrap(),
        expected
    );
    expected[0] = matched(0, Reason::Override);
    expected[4] = Outcome::Excluded;
    assert_eq!(
        lookup
            .correspond(
                &src,
                &[
                    Pair {
                        source: 0,
                        target: 0
                    },
                    Exclude(4)
                ],
                Twists::Defer
            )
            .unwrap(),
        expected
    );
}

#[test]
fn export_spellings_preserve_sides_numbering_and_local_controls() {
    let source = rig(&[
        "mixamorig:Hips",
        "mixamorig:Spine1",
        "mixamorig:LeftArm",
        "mixamorig:LeftForeArm",
        "mixamorig:LeftHand",
        "mixamorig:RightUpLeg",
        "mixamorig:RightLeg",
        "RightLowerLeg",
        "mixamorig:RightToeBase",
        "LeftLeg",
        "LeftHand.R",
        "DEF-hand.L.001",
        "hero:CTRL-hand.L",
        "hero:hair 1.1",
        "右腕",
    ]);
    let target = rig(&[
        "pelvis",
        "spine 2",
        "DEF-upper_arm.L",
        "lowerarm_l",
        "hand_l",
        "thigh_r",
        "DEF-shin.R",
        "toe.R",
        "hand.R",
        "hero:hair 1.1",
        "upperarm_r",
    ]);
    let found = Matcher::new(&target)
        .correspond(&source, &[], Twists::Defer)
        .unwrap();
    for (i, t) in [0, 1, 2, 3, 4, 5, 6, 6, 7].into_iter().enumerate() {
        assert_eq!(found[i], matched(t, Reason::Alias));
    }
    assert!(found[9..13].iter().all(|r| r == &gap(Gap::NoCandidate)));
    assert_eq!(found[13], gap(Gap::Chain));
    assert_eq!(found[14], matched(10, Reason::Alias));
}

#[test]
fn branch_evidence_narrows_ties_only_when_requested_and_supported() {
    let child = |name, p| Bone {
        parent: Some(p),
        ..Bone::named(name)
    };
    let target = Skeleton::new(vec![
        child("A:LeftHand", 4),
        child("B:LeftHand", 5),
        child("digit", 0),
        child("digit", 0),
        Bone::named("A:LeftForeArm"),
        Bone::named("B:LeftForeArm"),
        child("digit", 1),
        Bone::named("other"),
    ])
    .unwrap();
    let source = Skeleton::new(vec![
        child("hand_l", 2),
        child("digit", 0),
        child("unknown", 3),
        Bone::named("A:LeftForeArm"),
    ])
    .unwrap();
    let matcher = Matcher::new(&target);
    let tied = ambiguous(&[0, 1], Reason::Alias);
    let digits = ambiguous(&[2, 3, 6], Reason::Exact);
    let unknown = Outcome::Unresolved {
        gap: Gap::NoCandidate,
        ancestor: Some(3),
    };
    let arm = matched(4, Reason::Exact);
    let baseline = [tied.clone(), digits.clone(), unknown.clone(), arm.clone()];
    assert_eq!(
        matcher.correspond(&source, &[], Twists::Defer).unwrap(),
        baseline
    );
    let matcher = matcher.with_hierarchy();
    let run =
        |choices: &[unison::Choice]| matcher.correspond(&source, choices, Twists::Defer).unwrap();
    assert_eq!(
        run(&[]),
        [
            matched(0, Reason::Hierarchy),
            ambiguous(&[2, 3], Reason::Hierarchy),
            unknown.clone(),
            arm.clone(),
        ]
    );
    assert_eq!(
        run(&[Exclude(2)]),
        [tied.clone(), digits, Outcome::Excluded, arm]
    );
    // A matched forearm in another component cannot supply branch evidence.
    let mut detached = source.bones().to_vec();
    detached[0].parent = None;
    let detached = Skeleton::new(detached).unwrap();
    assert_eq!(
        matcher.correspond(&detached, &[], Twists::Defer).unwrap(),
        baseline
    );
    assert_eq!(
        run(&[Pair {
            source: 3,
            target: 7
        }])[0],
        tied
    );
    assert_eq!(
        run(&[Pair {
            source: 3,
            target: 5
        }]),
        [
            matched(1, Reason::Hierarchy),
            matched(6, Reason::Hierarchy),
            unknown,
            matched(5, Reason::Override),
        ]
    );
    assert_eq!(
        run(&[Pair {
            source: 0,
            target: 1
        }])[0],
        matched(1, Reason::Override)
    );
}

#[test]
fn structural_targets_distinguish_automatic_twists_from_explicit_pairs() {
    for reason in [Reason::Limb, Reason::NearbyTwist, Reason::NearestOnLimb] {
        assert_eq!(matched(1, reason).structural_target(), None);
    }
    assert_eq!(ambiguous(&[0, 1], Reason::Alias).structural_target(), None);
    assert_eq!(Outcome::Excluded.structural_target(), None);
    let source = rig(&["mixamorig:LeftArm", "腕捩1.L", "DEF-forearm.L"]);
    let target = rig(&["forearm.L", "upper arm.L"]);
    let rows = Matcher::new(&target)
        .correspond(
            &source,
            &[Pair {
                source: 1,
                target: 1,
            }],
            Twists::Defer,
        )
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(Outcome::structural_target)
            .collect::<Vec<_>>(),
        [Some(1), Some(1), Some(0)]
    );
}
