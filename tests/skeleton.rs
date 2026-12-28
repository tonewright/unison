//! Synthetic validation and hierarchy fixtures.

use unison::{Bone, Rest, Skeleton, SkeletonError::*};

fn child(parent: usize) -> Bone {
    Bone {
        parent: Some(parent),
        ..Bone::default()
    }
}

#[test]
fn validate_even_disconnected_components() {
    assert_eq!(
        Skeleton::new(vec![child(1)]),
        Err(InvalidParent { bone: 0, parent: 1 })
    );
    assert_eq!(Skeleton::new(vec![child(0)]), Err(Cycle(0)));
    assert_eq!(
        Skeleton::new(vec![Bone::default(), child(2), child(3), child(2)]),
        Err(Cycle(2))
    );
    assert!(Skeleton::new(vec![]).unwrap().bones().is_empty());
}

#[test]
fn head_and_linear_part_must_be_finite() {
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut head = [0.; 3];
        head[1] = invalid;
        let mut basis = [[0.; 3]; 3];
        basis[2][1] = invalid;
        for rest in [
            Rest { head, basis: None },
            Rest {
                head: [0.; 3],
                basis: Some(basis),
            },
        ] {
            let bad = Bone {
                rest: Some(rest),
                ..Bone::default()
            };
            assert_eq!(
                Skeleton::new(vec![Bone::default(), bad]),
                Err(NonFiniteRest(1))
            );
        }
    }
}

#[test]
fn unnamed_paths_stop_at_forks_and_names_without_reordering_rows() {
    let rows = vec![
        child(2),
        child(3),
        child(3),
        child(4),
        Bone::named("hips"),
        Bone::named("hips"),
    ];
    let rig = Skeleton::new(rows.clone()).unwrap();
    assert_eq!(rig.unnamed_chains(), [vec![2, 0], vec![1]]);
    assert_eq!(rig.bones(), rows);
}

#[test]
fn deep_reversed_chain_is_iterative() {
    const DEPTH: usize = 50_000;
    let mut rows: Vec<_> = (1..DEPTH).map(child).collect();
    rows.push(Bone::default());
    let rig = Skeleton::new(rows).unwrap();
    assert_eq!(rig.unnamed_chains()[0].len(), DEPTH);
}
