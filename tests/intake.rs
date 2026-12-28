//! Synthetic Take In comparisons and deliberate ambiguity handling.
use Role::{Body, Strand, Unknown};
use unison::{
    Bone, Choice, Gap, Reason, Rest, Skeleton,
    chains::{Comparison, Evidence, Kind, Mapping, Review, Role},
    intake::*,
};

mod support;

const RULES: Rules = Rules {
    radius: 0.03,
    min_drop: 0.5,
    weights: support::LIMITS,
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

#[test]
fn secondary_neck_loses_the_structural_slot_only_in_prepared_view() {
    let (b, t) = rig(&[NECK, HEAD]);
    let (a, rows) = rig(&[NECK, HEAD, ("neck 1", Some(1), 0., 1.7, Body(0))]);
    let intake = Intake::new(&b, &t, RULES).unwrap();
    assert_eq!(
        intake.resolve(&a, &rows, &[]).unwrap().rows[2],
        hit(0, Method::Direct(Reason::Segment))
    );
    let plan = intake.prepare(&a, &[]).unwrap();
    assert_eq!(plan.holders().collect::<Vec<_>>(), [Some(0), Some(1), None]);
    assert_eq!(
        plan.resolve(&rows).unwrap().rows[2],
        hit(1, Method::Ancestor(1))
    );
    let plan = intake
        .prepare(
            &a,
            &[
                Choice::Pair {
                    source: 2,
                    target: 0,
                },
                Choice::Pair {
                    source: 0,
                    target: 0,
                },
            ],
        )
        .unwrap();
    assert_eq!(
        plan.holders().collect::<Vec<_>>(),
        [Some(0), Some(1), Some(0)]
    );
}

#[test]
fn fold_the_shallowest_alias_then_reconnect_roots_and_measure_new_anchors() {
    let (b, t) = rig(&[NECK, HEAD]);
    let (a, rows) = rig(&[
        ("頭", Some(2), 0., 1.2, Body(0)),
        ("local", Some(0), 0., 0., Unknown),
        ("head", None, 0., 1.25, Body(0)),
        NECK,
    ]);
    let intake = Intake::new(&b, &t, RULES).unwrap();
    let plan = intake.prepare(&a, &[]).unwrap();
    assert_eq!(plan.representatives(), [2, 1, 2, 3]);
    assert_eq!(plan.skeleton().bones()[1].parent, Some(2));
    assert_eq!(plan.skeleton().bones()[2].parent, Some(3));
    assert_eq!(a.bones()[1].parent, Some(0));
    assert!(plan.resolve(&rows).is_err());
    let roles = [Body(0), Unknown, Body(0), Body(0)];
    let mass = [0., 1., 2., 1.];
    assert_eq!(
        plan.evidence(&roles, &mass, |_, _| None),
        Err(Error::MissingShared(1, 2))
    );
    let samples = plan
        .evidence(&roles, &mass, |i, p| {
            assert_eq!((i, p), (1, 2));
            Some(0.2)
        })
        .unwrap();
    let out = plan.resolve(&samples).unwrap();
    assert_eq!(out.rows[0], out.rows[2]);
    assert_eq!(out.rows[1], hit(1, Method::Ancestor(2)));
    assert_eq!(out.groups[0].shared_fraction, Some(0.2));
}

#[test]
fn equal_depth_aliases_require_a_choice_and_exclusions_survive() {
    let (b, t) = rig(&[NECK, HEAD]);
    let (a, rows) = rig(&[NECK, HEAD, ("頭", Some(0), 0., 1.25, Body(0))]);
    let intake = Intake::new(&b, &t, RULES).unwrap();
    assert!(matches!(intake.prepare(&a,&[]),Err(Error::TiedSources(v)) if v==[1,2]));
    let plan = intake.prepare(&a, &[Choice::Exclude(2)]).unwrap();
    assert_eq!(plan.resolve(&rows).unwrap().rows[2], Decision::Excluded);
}

fn vote(holder: usize, mass: f64) -> Vote {
    Vote {
        root: 3,
        holder,
        mass,
    }
}
#[test]
fn attachment_prefers_shared_ancestor_then_mass_across_trees() {
    for parent in [Some(0), None] {
        let (a, rows) = rig(&[
            NECK,
            ("arm.L", parent, 0.2, 1., Body(1)),
            ("arm.R", parent, -0.2, 1., Body(2)),
            ("Cape", None, 0., 0., Unknown),
        ]);
        let intake = Intake::new(&a, &rows, RULES).unwrap();
        // Keep the donor root out of the target vocabulary.
        let (a, _) = rig(&[
            NECK,
            ("arm.L", parent, 0.2, 1., Body(1)),
            ("arm.R", parent, -0.2, 1., Body(2)),
            ("loose", None, 0., 0., Unknown),
        ]);
        let attach = |votes: &[Vote]| intake.prepare(&a, &[]).unwrap().with_votes(votes);
        let plan = attach(&[vote(1, 0.5), vote(2, 0.75), vote(1, 0.5)]).unwrap();
        let p = if parent.is_some() { 0 } else { 1 };
        assert_eq!(plan.skeleton().bones()[3].parent, Some(p));
        assert_eq!(
            plan.resolve(&rows).unwrap().rows[3],
            hit(p, Method::Ancestor(p))
        );
        if parent.is_none() {
            assert!(
                matches!(attach(&[vote(1,1.),vote(2,1.)]),Err(Error::TiedSources(ids)) if ids==[1,2])
            );
        }
        for bad in [vote(1, 0.), vote(1, f64::NAN), vote(3, 1.), vote(40, 1.)] {
            assert!(matches!(attach(&[bad]), Err(Error::Vote(0))));
        }
    }
}

#[test]
fn never_attach_a_loose_root_to_its_own_descendant() {
    let (b, t) = rig(&[NECK]);
    let (a, _) = rig(&[
        ("local", None, 0., 0., Unknown),
        ("neck", Some(0), 0., 1., Body(0)),
    ]);
    let intake = Intake::new(&b, &t, RULES).unwrap();
    let result = intake.prepare(&a, &[]).unwrap().with_votes(&[Vote {
        root: 0,
        holder: 1,
        mass: 1.,
    }]);
    assert!(matches!(
        result,
        Err(Error::Skeleton(unison::SkeletonError::Cycle(_)))
    ));
}

#[test]
fn centering_averages_named_pairs_and_preserves_input_and_unknowns() {
    let (a, _) = rig(&[
        NECK,
        ("左腕", Some(0), 3., 1., Body(1)),
        ("upper arm.R", Some(0), -1., 3., Body(2)),
        ("local", Some(0), 4., 1., Unknown),
    ]);
    let aligned = centered(&a, &[Body(0), Body(1), Body(2), Unknown]).unwrap();
    assert_eq!(aligned.bones()[0].rest.unwrap().head, [1., 0., 1.]);
    assert_eq!(aligned.bones()[1].rest.unwrap().head, [3., 0., 2.]);
    assert_eq!(aligned.bones()[2].rest.unwrap().head, [-1., 0., 2.]);
    assert_eq!(aligned.bones()[3], a.bones()[3]);
    assert_eq!(a.bones()[0].rest.unwrap().head, [0., 0., 1.]);
}

const REACH: ReachRules = ReachRules {
    max_ratio: 1.5,
    min_displacement: 1e-4,
    boundary: Some(1.),
    fallback: Some(Kind::Hair),
};
fn falling(end: f64) -> [Row; 4] {
    [
        NECK,
        HEAD,
        ("a", Some(1), 0.25, 1.25, Unknown),
        ("b", Some(2), 0.25, end, Unknown),
    ]
}
const TARGET: [Row; 4] = [
    NECK,
    HEAD,
    ("hair 1.1", Some(1), 0.25, 1.25, HAIR),
    ("hair 1.2", Some(2), 0.25, 1., HAIR),
];

#[test]
fn reach_is_independent_of_fallback_or_swing_links() {
    let orphan = run(&falling(0.75), &[NECK, HEAD], &[]);
    assert_eq!(
        orphan.rows[2..],
        [hit(1, Method::Ancestor(1)), hit(1, Method::Ancestor(1))]
    );
    let strand = &orphan.reach[0];
    assert_eq!(strand.target, Ok(None));
    assert_eq!(strand.assess(REACH), Ok(Assessment::Below(Kind::Hair)));
    assert_eq!(
        strand.assess(ReachRules {
            fallback: None,
            ..REACH
        }),
        Ok(Assessment::Unclassified)
    );
    assert_eq!(
        strand.assess(ReachRules {
            fallback: Some(Kind::Skirt),
            boundary: None,
            ..REACH
        }),
        Ok(Assessment::MissingBoundary(Kind::Skirt))
    );
    let linked = run(&falling(0.75), &TARGET, &[]);
    assert_eq!(
        linked.rows[2..],
        [hit(2, Method::Swing), hit(3, Method::Swing)]
    );
    assert_eq!(linked.reach[0].target, Ok(Some((2, 0.25))));
    assert_eq!(
        linked.reach[0].assess(REACH),
        Ok(Assessment::Long(Kind::Hair))
    );
}

#[test]
fn exact_ratio_landmark_and_offset_limits_do_not_trigger() {
    for (end, target) in [(0.875, &TARGET[..]), (1., &TARGET[..2])] {
        let r = run(&falling(end), target, &[]);
        assert_eq!(r.reach[0].assess(REACH), Ok(Assessment::Within(Kind::Hair)));
    }
    let r = run(&falling(0.75), &TARGET[..2], &[]);
    assert_eq!(
        r.reach[0].assess(ReachRules {
            min_displacement: 0.25,
            ..REACH
        }),
        Ok(Assessment::Within(Kind::Hair))
    );
    assert!(
        r.reach[0]
            .assess(ReachRules {
                boundary: Some(f64::NAN),
                ..REACH
            })
            .is_err()
    );
    let up = run(&falling(1.75), &TARGET[..2], &[]);
    assert_eq!(up.reach[0].assess(REACH), Ok(Assessment::Unclassified));
}

#[test]
fn no_azimuth_required_without_a_target_and_no_fallback_on_ties() {
    let src = [
        NECK,
        HEAD,
        ("hair 1", Some(1), 0., 1.25, HAIR),
        ("hair 2", Some(2), 0., 0.75, HAIR),
    ];
    let r = run(&src, &[NECK, HEAD], &[]);
    assert_eq!(r.proposals[0].mapping, Err(Review::NoTarget));
    assert_eq!(r.reach[0].assess(REACH), Ok(Assessment::Below(Kind::Hair)));
    let ties = run(&falling(0.75), &[NECK, HEAD, TARGET[2], TARGET[2]], &[]);
    assert!(matches!(
        ties.reach[0].assess(REACH),
        Ok(Assessment::Review(Review::Tie(Comparison::Angle, _)))
    ));
}

#[test]
fn structural_paths_include_blended_targets_and_all_longest_tips() {
    let (b, mut t) = rig(&[
        NECK,
        HEAD,
        TARGET[2],
        TARGET[3],
        ("hair 1.3", Some(3), 0.25, 0.75, HAIR),
        ("hair 1.4", Some(2), 0.25, 0.75, HAIR),
        ("hair 1.5", Some(2), 0.25, 1., HAIR),
    ]);
    for row in &mut t[2..] {
        row.shared = 0.8;
    }
    let intake = Intake::new(&b, &t, RULES).unwrap();
    let (group, shape) = intake.target().shapes().next().unwrap();
    assert_eq!(group.status, unison::chains::Status::BodyHelper);
    let s = shape.unwrap();
    assert_eq!(s.run, 0.5);
    assert_eq!(s.lowest, 0.75);
    assert_eq!(s.tips().collect::<Vec<_>>(), [4, 5]);
    assert_eq!(s.path(4), Some(vec![2, 3, 4]));
    assert_eq!(s.path(5), Some(vec![2, 5]));
    assert_eq!(s.path(6), None);
    assert_eq!(
        s.fractions().collect::<Vec<_>>(),
        [(2, 0.), (3, 0.5), (4, 1.), (5, 1.), (6, 0.5)]
    );
    let (a, rows) = rig(&falling(0.75));
    let r = intake.resolve(&a, &rows, &[]).unwrap();
    assert_eq!(r.reach[0].target, Ok(None));
}

#[test]
fn indexed_proximity_agrees_with_a_full_three_dimensional_scan() {
    const SIDE: usize = 7;
    const COUNT: usize = SIDE.pow(3);
    // Center both grids on zero. Binary fractions keep exact distance ties.
    let grid = |tag: &str, spacing: f64| {
        let bones = (0..COUNT)
            .map(|i| {
                let head = std::array::from_fn(|axis| {
                    let j = (i / [1, SIDE, SIDE * SIDE][axis]) % SIDE;
                    (j as f64 - (SIDE / 2) as f64) * spacing
                });
                Bone {
                    rest: Some(Rest { head, basis: None }),
                    ..Bone::named(format!("{tag} {i}"))
                }
            })
            .collect();
        Skeleton::new(bones).unwrap()
    };
    let target = grid("target", 1. / 16.);
    let source = grid("source", 1. / 32.);
    let rows = vec![
        Evidence {
            role: Body(0),
            mass: 1.,
            shared: 0.
        };
        COUNT
    ];
    for radius in [0., 1. / 32., 0.06, 1.] {
        let intake = Intake::new(&target, &rows, Rules { radius, ..RULES }).unwrap();
        let r = intake.resolve(&source, &rows, &[]).unwrap();
        for (i, bone) in source.bones().iter().enumerate() {
            let [x, y, z] = bone.rest.unwrap().head;
            let mut candidates = Vec::new();
            let mut min = radius;
            for (j, b) in target.bones().iter().enumerate() {
                let [a, b, c] = b.rest.unwrap().head;
                let d = (x - a).hypot(y - b).hypot(z - c);
                if d < min {
                    min = d;
                    candidates.clear();
                }
                if d == min {
                    candidates.push(j);
                }
            }
            let expected = match candidates.as_slice() {
                [] => Decision::Review(Issue::Gap(Gap::NoCandidate)),
                &[target] => Decision::Match {
                    target,
                    method: Method::Position,
                    distance: Some(min),
                },
                _ => Decision::Review(Issue::Position(candidates)),
            };
            assert_eq!(r.rows[i], expected, "joint {i} radius {radius}");
        }
    }
}

#[test]
fn choose_a_complete_target_path_with_original_indices_and_no_mask_bypass() {
    use unison::chains::{ChainError, PathChoice};
    let (b, t) = rig(&[
        NECK,
        HEAD,
        TARGET[2],
        TARGET[3],
        ("hair 1.3", Some(3), 0.25, 0.75, HAIR),
        ("hair 1.4", Some(2), 0.25, 0.75, HAIR),
        ("hair 1.5", Some(2), 0.25, 1., HAIR),
    ]);
    let (a, rows) = rig(&[
        NECK,
        HEAD,
        ("hair 2.1", Some(1), 0.25, 1.25, HAIR),
        ("hair 2.2", Some(2), 0.25, 1., HAIR),
        ("hair 2.3", Some(3), 0.25, 0.75, HAIR),
    ]);
    let intake = Intake::new(&b, &t, RULES).unwrap();
    let plan = intake.prepare(&a, &[]).unwrap();
    let path = PathChoice {
        source: 2,
        target: 2,
        tip: 4,
    };
    assert_eq!(
        plan.resolve(&rows).unwrap().rows[4],
        Decision::Review(Issue::Position(vec![4, 5]))
    );
    let chosen = plan.resolve_with_paths(&rows, &[path]).unwrap();
    assert_eq!(chosen.rows[3], hit(3, Method::SelectedPath(4)));
    assert_eq!(chosen.rows[4], hit(4, Method::SelectedPath(4)));
    let other = intake
        .resolve_with_paths(&a, &rows, &[], &[PathChoice { tip: 5, ..path }])
        .unwrap();
    assert_eq!(other.rows[4], hit(5, Method::SelectedPath(5)));
    assert_eq!(other.rows[3], Decision::Review(Issue::Chain(2)));
    for bad in [
        vec![path, path],
        vec![PathChoice { tip: 6, ..path }],
        vec![PathChoice { target: 3, ..path }],
        vec![PathChoice { tip: 3, ..path }],
    ] {
        assert_eq!(
            plan.resolve_with_paths(&rows, &bad),
            Err(Error::Chains(ChainError::Path(2)))
        );
    }
    for choice in [
        Choice::Exclude(3),
        Choice::Pair {
            source: 3,
            target: 1,
        },
    ] {
        assert_eq!(
            intake.resolve_with_paths(&a, &rows, &[choice], &[path]),
            Err(Error::Chains(ChainError::Path(2)))
        );
    }
}

// Expected target and intake reason from the synthetic Overtone comparison.
// Overtone's "Word" also includes nearby twists and compatible heads.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum By {
    Word,
    Chain,
    Nearest,
}
fn reference_case(src: &[Row], dst: &[Row], tail: &[(usize, By)], outruns: bool) {
    let (a, rows) = rig(src);
    let (b, t) = rig(dst);
    let r = Intake::new(&b, &t, RULES)
        .unwrap()
        .prepare(&a, &[])
        .unwrap()
        .resolve(&rows)
        .unwrap();
    let found: Vec<_> = r
        .rows
        .iter()
        .map(|d| {
            let Decision::Match {
                target,
                method,
                distance,
            } = *d
            else {
                panic!("unexpected review {d:?} on {src:?}")
            };
            let by = match method {
                Method::Swing | Method::Cloth | Method::SelectedPath(_) => By::Chain,
                Method::Ancestor(_) => By::Nearest,
                Method::Direct(_) if distance.is_some_and(|x| x > RULES.radius) => By::Nearest,
                _ => By::Word,
            };
            (target, by)
        })
        .collect();
    assert_eq!(&found[..2], &[(0, By::Word), (1, By::Word)]);
    assert_eq!(&found[2..], tail, "{src:?} against {dst:?}");
    let kept: Vec<_> = r
        .reach
        .iter()
        .filter(|s| {
            matches!(
                s.assess(REACH).unwrap(),
                Assessment::Long(_) | Assessment::Below(_)
            )
        })
        .map(|s| s.root)
        .collect();
    assert_eq!(
        kept,
        if outruns { vec![2] } else { vec![] },
        "{src:?} against {dst:?}"
    );
}

#[test]
fn overtone_straight_strand_and_fallback_grid() {
    use By::*;
    for length in 1..=8 {
        for target in 0..=8 {
            let mut dst = TARGET;
            dst[3].3 = 1.25 - f64::from(target) / 8.;
            let dst = if target == 0 { &dst[..2] } else { &dst[..] };
            for role in [HAIR, Unknown] {
                let mut src = falling(1.25 - f64::from(length) / 8.);
                if role == HAIR {
                    src[2].0 = "hair 2.1";
                    src[3].0 = "hair 2.2";
                    src[2].4 = role;
                    src[3].4 = role;
                }
                let tail = if target == 0 {
                    [(1, Nearest); 2]
                } else {
                    [
                        (2, if role == HAIR { Word } else { Chain }),
                        (
                            3,
                            if role == HAIR && target == length {
                                Word
                            } else {
                                Chain
                            },
                        ),
                    ]
                };
                let outruns = if target == 0 {
                    length > 2
                } else {
                    2 * length > 3 * target
                };
                reference_case(&src, dst, &tail, outruns);
            }
        }
    }
    let plain = [NECK, HEAD];
    for step in -50i32..=50 {
        let d = f64::from(step) / 256.;
        // 7/256 m falls inside the 3 cm radius, 8/256 m outside.
        let close = step.abs() <= 7;
        let twist = [
            NECK,
            HEAD,
            ("forearm twist 2.L", Some(1), 0.25 + d, 1., Body(0)),
        ];
        let limb = [NECK, HEAD, ("forearm.L", Some(1), 0.25, 1., Body(0))];
        reference_case(
            &twist,
            &limb,
            &[(2, if close { Word } else { Nearest })],
            false,
        );
        let chest = [NECK, HEAD, ("chest", Some(1), 0., 1. + d, Body(0))];
        reference_case(
            &chest,
            &plain,
            &[if close { (0, Word) } else { (1, Nearest) }],
            false,
        );
        reference_case(
            &[NECK, HEAD, ("local", Some(1), 0., 1. + d, Unknown)],
            &plain,
            &[(1, Nearest)],
            false,
        );
    }
    reference_case(
        &[NECK, HEAD, ("neck 1", Some(1), 0., 1.7, Body(0))],
        &plain,
        &[(1, Nearest)],
        false,
    );
}

#[test]
fn preparation_keeps_namespaces_separate_after_semantic_matching() {
    let (source, _) = rig(&[
        ("A:LeftHand", None, 0., 0., Body(0)),
        ("B:LeftHand", Some(2), 0., 0., Body(0)),
        ("B:LeftForeArm", None, 0., 0., Body(0)),
    ]);
    let (target, rows) = rig(&[
        ("A:LeftHand", None, 0., 0., Body(0)),
        ("B:LeftHand", Some(2), 0., 0., Body(0)),
        ("B:LeftForeArm", None, 0., 0., Body(0)),
    ]);
    let index = Intake::new(&target, &rows, RULES).unwrap().with_hierarchy();
    let prepared = index.prepare(&source, &[]).unwrap();
    assert_eq!(prepared.representatives(), &[0, 1, 2]);
    assert_eq!(
        prepared.holders().collect::<Vec<_>>(),
        [Some(0), Some(1), Some(2)]
    );
}

#[test]
fn scoped_sides_apply_to_positional_fallback_and_ancestry() {
    let (source, rows) = rig(&[
        ("mixamorig:LeftFoot", None, 0., 0., Body(0)),
        ("DEF-hand.L", Some(2), 0., 0., Body(0)),
        ("A:LeftForeArm", None, 0., 0., Body(0)),
    ]);
    let (target, t) = rig(&[
        ("mixamorig:RightUpLeg", None, 0., 0., Body(0)),
        ("mixamorig:LeftUpLeg", None, 0.02, 0., Body(0)),
        ("A:LeftForeArm", None, 0., 1., Body(0)),
        ("A:LeftHand", Some(2), 0., 1., Body(0)),
        ("B:LeftHand", None, 0., 1., Body(0)),
    ]);
    let result = Intake::new(&target, &t, RULES)
        .unwrap()
        .with_hierarchy()
        .resolve(&source, &rows, &[])
        .unwrap();
    assert_eq!(
        result.rows[0],
        Decision::Match {
            target: 1,
            method: Method::Position,
            distance: Some(0.02)
        }
    );
    assert_eq!(result.rows[1], hit(3, Method::Direct(Reason::Hierarchy)));
}
