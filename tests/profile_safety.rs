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
