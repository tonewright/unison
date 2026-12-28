//! Weighted forks with known distances, independent of host formats.
use Role::*;
use unison::{Bone, Rest, Skeleton, chains::*};

mod support;
use support::LIMITS;

const INTAKE: Mode = Mode::Intake { min_drop: 0.5 };
const HAIR: Role = Strand(Kind::Hair);

// Index 0 is the support. Each pair is (parent row, absolute vertical
// offset in eighths of a metre). The first entry describes joint 1.
type Row = (usize, i32);
fn rig(rows: &[Row]) -> Skeleton {
    let at = |x, z| {
        Some(Rest {
            head: [x, 0., z],
            basis: None,
        })
    };
    let mut bones = vec![Bone {
        rest: at(0., 1.),
        ..Bone::named("head")
    }];
    bones.extend(rows.iter().map(|&(parent, z)| Bone {
        parent: Some(parent),
        rest: at(0.5, 1. - f64::from(z) / 8.),
        ..Bone::default()
    }));
    Skeleton::new(bones).unwrap()
}

fn analyze(rig: &Skeleton, role: Role) -> Chains<'_> {
    let mut rows = vec![
        Evidence {
            role,
            mass: 1.,
            shared: 0.125
        };
        rig.bones().len()
    ];
    rows[0] = Evidence {
        role: Body(0),
        mass: 10.,
        shared: 0.,
    };
    Chains::analyze(rig, &rows, LIMITS).unwrap()
}

fn links(src: &[Row], dst: &[Row], role: Role, mode: Mode) -> Vec<Result<usize, Review>> {
    let a = rig(src);
    let b = rig(dst);
    let proposals = analyze(&a, role).suggest(&analyze(&b, HAIR), mode).unwrap();
    assert_eq!(proposals.len(), 1);
    let Mapping::Swing { root, joints } = proposals.into_iter().next().unwrap().mapping.unwrap()
    else {
        panic!()
    };
    assert_eq!(root, 1);
    assert_eq!(joints.len(), src.len());
    let mut out = vec![None; src.len()];
    for j in joints {
        assert!(out[j.source - 1].replace(j.target).is_none());
    }
    out.into_iter().map(Option::unwrap).collect()
}

fn line(steps: i32) -> Vec<Row> {
    (0..=steps).map(|d| (d as usize, d)).collect()
}

#[test]
fn short_first_edge_can_reach_the_longest_tip() {
    let src = [(0, 0), (1, 2), (2, 8)];
    for (dst, middle) in [
        ([(0, 0), (1, 5), (1, 2), (3, 8)], 3),
        ([(0, 0), (1, 2), (1, 5), (2, 8)], 2),
    ] {
        for (role, mode) in [(HAIR, Mode::Declared), (HAIR, INTAKE), (Unknown, INTAKE)] {
            assert_eq!(links(&src, &dst, role, mode), [Ok(1), Ok(middle), Ok(4)]);
        }
    }
}

#[test]
fn all_source_branches_use_the_same_denominator_and_keep_indices() {
    let src = [(0, 0), (4, 6), (1, 2), (1, 3), (3, 8)];
    assert_eq!(
        links(&src, &line(8), HAIR, Mode::Declared),
        [Ok(1), Ok(7), Ok(3), Ok(4), Ok(9)]
    );
}

#[test]
fn total_is_arc_length_even_when_a_branch_doubles_back() {
    let dst = [(0, 0), (1, 5), (1, 4), (3, 0)];
    assert_eq!(
        links(&[(0, 0), (1, 4), (2, 8)], &dst, HAIR, INTAKE),
        [Ok(1), Ok(3), Ok(4)]
    );
}

#[test]
fn equal_paths_keep_shared_prefix_and_every_per_path_winner() {
    let dst = [(0, 0), (1, 2), (2, 3), (3, 8), (2, 7), (5, 8), (2, 6)];
    let rows = links(&line(8), &dst, HAIR, Mode::Declared);
    assert_eq!(rows[0], Ok(1));
    assert_eq!(rows[1], Err(Review::Tie(Comparison::Fraction, vec![1, 2])));
    assert_eq!(rows[2], Ok(2));
    // At 3/8, joint 3 is exact on one path. Joint 2 wins on the other.
    assert_eq!(rows[3], Err(Review::Tie(Comparison::Path, vec![2, 3])));
    assert_eq!(rows[5], Err(Review::Tie(Comparison::Path, vec![3, 5])));
    assert_eq!(rows[8], Err(Review::Tie(Comparison::Path, vec![4, 6])));
}

#[test]
fn parent_order_and_equal_terminal_heads_do_not_break_ties() {
    let dst = [(0, 0), (5, 8), (1, 8), (3, 8), (1, 1)];
    let rows = links(&line(8), &dst, HAIR, INTAKE);
    assert_eq!(rows[8], Err(Review::Tie(Comparison::Path, vec![2, 3, 4])));
    assert_eq!(rows[1], Err(Review::Tie(Comparison::Path, vec![1, 5])));
}

#[test]
fn zero_length_multijoint_groups_are_not_singletons() {
    let zero = rig(&[(0, 0), (1, 0), (1, 0)]);
    let single = rig(&[(0, 0)]);
    let a = analyze(&zero, HAIR);
    let b = analyze(&single, HAIR);
    for (src, dst) in [(&a, &b), (&b, &a)] {
        assert_eq!(
            src.suggest(dst, Mode::Declared).unwrap()[0].mapping,
            Err(Review::Geometry)
        );
    }
}

// Slow independent oracle for five-joint trees. Enumerate root-to-leaf
// paths explicitly. Compare depth/longest to step/8 by cross multiplication.
fn oracle(dst: &[Row], step: i32) -> Vec<usize> {
    let longest = dst.iter().map(|r| r.1).max().unwrap();
    let mut ids = Vec::new();
    for tip in 1..=dst.len() {
        if dst[tip - 1].1 != longest || dst.iter().any(|r| r.0 == tip) {
            continue;
        }
        let mut path = Vec::new();
        let mut i = tip;
        while i != 0 {
            path.push((i, (dst[i - 1].1 * 8 - step * longest).abs()));
            i = dst[i - 1].0;
        }
        let best = path.iter().map(|p| p.1).min().unwrap();
        ids.extend(path.iter().filter(|p| p.1 == best).map(|p| p.0));
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[test]
fn exhaustive_small_trees_agree_with_explicit_paths() {
    let src = line(8);
    let mut count = 0;
    // Each new joint chooses one earlier parent and a length of 0, 1 or 2.
    const TREES: usize = 2 * 3 * 4;
    const LENGTH_SETS: usize = 3usize.pow(4);
    for mut code in 0..TREES * LENGTH_SETS {
        let mut dst = vec![(0, 0)];
        for i in 1..=4 {
            let parent = 1 + code % i;
            code /= i;
            let length = (code % 3) as i32;
            code /= 3;
            dst.push((parent, dst[parent - 1].1 + length));
        }
        if dst.iter().all(|r| r.1 == 0) {
            continue;
        }
        for (step, link) in links(&src, &dst, HAIR, Mode::Declared)
            .into_iter()
            .enumerate()
        {
            let ids = match link {
                Ok(i) => vec![i],
                Err(Review::Tie(_, ids)) => ids,
                other => panic!("{other:?}"),
            };
            assert_eq!(ids, oracle(&dst, step as i32), "{dst:?} at {step}/8");
            count += 1;
        }
    }
    // Skip the all-zero lengths. Each other tree checks nine source joints.
    assert_eq!(count, TREES * (LENGTH_SETS - 1) * 9);
}

#[test]
fn midpoint_of_one_third_and_two_thirds_keeps_both_joints() {
    let rows = links(&line(2), &line(3), HAIR, Mode::Declared);
    assert_eq!(rows[1], Err(Review::Tie(Comparison::Fraction, vec![2, 3])));
}

#[test]
fn pinned_comparison_grid_uses_complete_path_lengths() {
    let mut checks = 0;
    for a in 1..=3 {
        for b in 1..=3 {
            for left in 4..=6 {
                for right in 4..=6 {
                    let dst = [(0, 0), (1, a), (1, b), (2, left), (3, right)];
                    for src in [line(8), vec![(0, 0), (1, 2), (1, 1), (2, 8), (3, 6)]] {
                        for (role, mode) in
                            [(HAIR, Mode::Declared), (HAIR, INTAKE), (Unknown, INTAKE)]
                        {
                            for (row, pick) in src.iter().zip(links(&src, &dst, role, mode)) {
                                let winners = oracle(&dst, row.1);
                                match pick {
                                    Ok(id) => assert_eq!(winners, [id]),
                                    Err(Review::Tie(_, ids)) => assert_eq!(winners, ids),
                                    other => panic!("{other:?} for {dst:?}"),
                                }
                                checks += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    // Four independent lengths, two source rigs and three matching policies.
    assert_eq!(checks, 3usize.pow(4) * (9 + 5) * 3);
}

#[test]
fn nested_forks_and_reordered_source_keep_per_joint_candidates() {
    // All three leaves reach depth eight. The shorter spur at row 7 is ineligible.
    let dst = [(0, 0), (1, 2), (2, 5), (2, 8), (3, 8), (3, 8), (1, 7)];
    let src = [(0, 0), (4, 8), (1, 1), (1, 2), (4, 5)];
    let rows = links(&src, &dst, HAIR, Mode::Declared);
    assert_eq!(rows[0], Ok(1));
    assert_eq!(rows[1], Err(Review::Tie(Comparison::Path, vec![4, 5, 6])));
    assert_eq!(rows[2], Err(Review::Tie(Comparison::Fraction, vec![1, 2])));
    assert_eq!(rows[3], Ok(2));
    assert_eq!(rows[4], Err(Review::Tie(Comparison::Path, vec![2, 3, 4])));
}

#[test]
fn bent_target_uses_three_dimensional_edge_lengths() {
    let src = rig(&[(0, 0), (1, 5), (2, 8)]);
    let mut dst = rig(&[(0, 0), (1, 6), (1, 0), (3, 3)]).bones().to_vec();
    // Offset 3/8 along X and 4/8 along Y, then descend 3/8.
    for i in [3, 4] {
        let p = &mut dst[i].rest.as_mut().unwrap().head;
        p[0] += 0.375;
        p[1] += 0.5;
    }
    let dst = Skeleton::new(dst).unwrap();
    let groups = analyze(&src, HAIR)
        .suggest(&analyze(&dst, HAIR), Mode::Declared)
        .unwrap();
    let Ok(Mapping::Swing { joints, .. }) = &groups[0].mapping else {
        panic!()
    };
    assert_eq!(joints[1].target, Ok(3));
    assert_eq!(joints[2].target, Ok(4));
}

#[test]
fn singleton_targets_and_sources_keep_the_root_rule() {
    let single = [(0, 0)];
    let fork = [(0, 0), (1, 3), (1, 3)];
    assert_eq!(links(&single, &fork, HAIR, Mode::Declared), [Ok(1)]);
    assert_eq!(
        links(&fork, &single, HAIR, Mode::Declared),
        [Ok(1), Ok(1), Ok(1)]
    );
}
