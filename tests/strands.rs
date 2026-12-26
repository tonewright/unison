//! Synthetic comparison with the two Overtone policies.
use Role::*;
use unison::{Bone, Rest, Skeleton, chains::*};

const LIMITS: Limits = Limits {
    min_mass: 1e-9,
    fork_mass: 1e-6,
    max_shared: 0.5,
};
const INTAKE: Mode = Mode::Intake { min_drop: 0.5 };
type Row = (Option<usize>, Role, [f64; 3], f64, f64);
const BASE: Row = (None, Body(1), [0., 0., 1.], 10., 0.);
fn joint(parent: usize, role: Role, x: f64, z: f64) -> Row {
    (Some(parent), role, [x, 0., z], 1., 0.125)
}
fn rig(rows: &[Row]) -> Skeleton {
    Skeleton::new(
        rows.iter()
            .map(|&(parent, _, head, _, _)| Bone {
                parent,
                rest: Some(Rest { head, basis: None }),
                ..Bone::default()
            })
            .collect(),
    )
    .unwrap()
}
fn analyze<'a>(rig: &'a Skeleton, rows: &[Row]) -> Chains<'a> {
    let evidence: Vec<_> = rows
        .iter()
        .map(|&(_, role, _, mass, shared)| Evidence { role, mass, shared })
        .collect();
    Chains::analyze(rig, &evidence, LIMITS).unwrap()
}
fn compare(src: &[Row], dst: &[Row], mode: Mode) -> Vec<Proposal> {
    let a = rig(src);
    let b = rig(dst);
    analyze(&a, src).suggest(&analyze(&b, dst), mode).unwrap()
}
fn link(source: usize, target: usize) -> Joint {
    Joint {
        source,
        target: Ok(target),
    }
}

fn fork(kind: Role) -> Vec<Row> {
    vec![
        BASE,
        (Some(0), Unknown, [0., 0., 1.], 0., 0.),
        joint(1, kind, 0.5, 0.875),
        joint(2, kind, 0.5, 0.5),
        (Some(1), kind, [-0.5, 0., 0.875], 1., 0.75),
        (Some(4), kind, [-0.5, 0., 0.5], 1., 0.75),
    ]
}
fn two_paths(kind: Kind) -> Vec<Row> {
    let k = Strand(kind);
    vec![
        BASE,
        joint(0, k, -0.5, 0.875),
        joint(1, k, -0.5, 0.5),
        joint(0, k, 0.5, 0.875),
        joint(3, k, 0.5, 0.5),
    ]
}

#[test]
fn declared_and_intake_agree_on_known_free_strands_and_skip_the_helper() {
    for k in [Kind::Skirt, Kind::Hair] {
        let target = two_paths(k);
        let source = fork(Strand(k));
        for mode in [Mode::Declared, INTAKE] {
            let proposals = compare(&source, &target, mode);
            assert_eq!(
                proposals,
                [Proposal {
                    root: 2,
                    kind: Some(k),
                    mapping: Ok(Mapping::Swing {
                        root: 3,
                        joints: vec![link(2, 3), link(3, 4)]
                    })
                }]
            );
        }
    }
}

#[test]
fn intake_infers_a_free_strand_on_a_copy_and_lays_cloth_individually() {
    let source = fork(Unknown);
    let a = rig(&source);
    let analyzed = analyze(&a, &source);
    for kind in [Kind::Skirt, Kind::Hair, Kind::Cloth] {
        let dest = two_paths(kind);
        let b = rig(&dest);
        let target = analyze(&b, &dest);
        let expected = vec![link(2, 3), link(3, 4)];
        let mapping = if kind == Kind::Cloth {
            Mapping::Cloth(expected)
        } else {
            Mapping::Swing {
                root: 3,
                joints: expected,
            }
        };
        assert_eq!(
            analyzed.suggest(&target, INTAKE).unwrap(),
            [Proposal {
                root: 2,
                kind: Some(kind),
                mapping: Ok(mapping)
            }]
        );
        assert_eq!(
            analyzed.suggest(&target, Mode::Declared).unwrap(),
            [Proposal {
                root: 2,
                kind: None,
                mapping: Err(Review::Deferred)
            }]
        );
    }
    assert_eq!(a, rig(&source));
}

#[test]
fn cloth_must_be_strictly_closer_than_riding_the_anchor() {
    let cloth = Strand(Kind::Cloth);
    let source = [BASE, joint(0, cloth, 0.125, 1.), joint(1, cloth, 0.25, 1.)];
    let target = [BASE, joint(0, cloth, 0.25, 1.)];
    assert_eq!(
        compare(&source, &target, Mode::Declared)[0].mapping,
        Err(Review::Deferred)
    );
    assert_eq!(
        compare(&source, &target, INTAKE)[0].mapping,
        Ok(Mapping::Cloth(vec![
            Joint {
                source: 1,
                target: Err(Review::NearBody)
            },
            link(2, 1)
        ]))
    );
}

#[test]
fn ambiguity_survives_kind_angle_and_fraction_comparisons() {
    let source = fork(Unknown);
    let mut target = two_paths(Kind::Hair);
    for i in [1, 2] {
        target[i].2[0] = 0.5;
    }
    assert_eq!(
        compare(&source, &target, INTAKE)[0].mapping,
        Err(Review::Tie(Comparison::Angle, vec![1, 3]))
    );
    for i in [1, 2] {
        target[i].1 = Strand(Kind::Cloth);
    }
    assert_eq!(
        compare(&source, &target, INTAKE)[0].mapping,
        Err(Review::Tie(Comparison::Kind, vec![1, 2, 3, 4]))
    );
    let hair = Strand(Kind::Hair);
    let src = [
        BASE,
        joint(0, hair, 0.5, 1.),
        joint(1, hair, 0.5, 0.75),
        joint(2, hair, 0.5, 0.5),
    ];
    let dest = two_paths(Kind::Hair);
    assert_eq!(
        compare(&src, &dest, Mode::Declared)[0].mapping,
        Ok(Mapping::Swing {
            root: 3,
            joints: vec![
                link(1, 3),
                Joint {
                    source: 2,
                    target: Err(Review::Tie(Comparison::Fraction, vec![3, 4]))
                },
                link(3, 4)
            ]
        })
    );
}

#[test]
fn reject_flat_strands_unrelated_regions_and_nearby_helpers() {
    let mut target = two_paths(Kind::Skirt);
    let mut src = fork(Unknown);
    src[3].2[2] = 0.875;
    assert_eq!(
        compare(&src, &target, INTAKE)[0].mapping,
        Err(Review::NotHanging)
    );
    src[3].2[2] = 0.5;
    target[0].1 = Body(2);
    assert_eq!(
        compare(&src, &target, INTAKE)[0].mapping,
        Err(Review::NoTarget)
    );
    target[0].1 = Body(1);
    target[3].4 = 1.;
    target[4].4 = 1.;
    assert_eq!(
        compare(&src, &target, INTAKE)[0].mapping,
        Err(Review::NearBody)
    );
}

#[test]
fn missing_heads_and_nonpaths_are_reviewable() {
    let src = fork(Unknown);
    let target = two_paths(Kind::Skirt);
    let a = rig(&src);
    let mut bad = rig(&target).bones().to_vec();
    bad[1].rest = None;
    let b = Skeleton::new(bad).unwrap();
    let source = analyze(&a, &src);
    let dest = analyze(&b, &target);
    assert_eq!(
        source.suggest(&dest, INTAKE).unwrap()[0].mapping,
        Err(Review::MissingHead)
    );
    assert_eq!(
        source.suggest(&dest, Mode::Intake { min_drop: f64::NAN }),
        Err(ChainError::Limits)
    );
    let mut branch = fork(Strand(Kind::Skirt));
    branch.push(joint(2, Strand(Kind::Skirt), 0.6, 0.3));
    assert_eq!(
        compare(&branch, &target, INTAKE)[0].mapping,
        Err(Review::Branch)
    );
}

#[test]
fn reference_grid_keeps_the_same_links_when_targets_swap_sides() {
    for k in [Kind::Hair, Kind::Skirt, Kind::Cloth] {
        for role in [Strand(k), Unknown] {
            for share in [0., 0.125, 0.5, 0.50001, 0.875] {
                for reverse in [false, true] {
                    let mut a = fork(role);
                    a[2].4 = share;
                    a[3].4 = share;
                    let mut b = two_paths(k);
                    if reverse {
                        for r in &mut b[1..] {
                            r.2[0] *= -1.;
                        }
                    }
                    for mode in [Mode::Declared, INTAKE] {
                        let proposals = compare(&a, &b, mode);
                        if share > LIMITS.max_shared {
                            assert!(proposals.is_empty());
                            continue;
                        }
                        let root = if reverse { 1 } else { 3 };
                        let joints = vec![link(2, root), link(3, root + 1)];
                        let mapping =
                            if mode == Mode::Declared && (role == Unknown || k == Kind::Cloth) {
                                Err(Review::Deferred)
                            } else if k == Kind::Cloth {
                                Ok(Mapping::Cloth(joints))
                            } else {
                                Ok(Mapping::Swing { root, joints })
                            };
                        assert_eq!(proposals.len(), 1);
                        assert_eq!(proposals[0].mapping, mapping);
                    }
                }
            }
        }
    }
}

#[test]
fn coincident_target_heads_keep_all_tied_indices_in_row_order() {
    let hair = Strand(Kind::Hair);
    let src = [BASE, joint(0, hair, 0.5, 1.), joint(1, hair, 0.5, 0.5)];
    let dst = [
        BASE,
        joint(2, hair, 0.5, 1.),
        joint(0, hair, 0.5, 1.),
        joint(1, hair, 0.5, 0.5),
    ];
    assert_eq!(
        compare(&src, &dst, Mode::Declared)[0].mapping,
        Ok(Mapping::Swing {
            root: 2,
            joints: vec![
                Joint {
                    source: 1,
                    target: Err(Review::Tie(Comparison::Fraction, vec![1, 2]))
                },
                link(2, 3)
            ]
        })
    );
}
