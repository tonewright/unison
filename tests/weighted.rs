//! Synthetic aggregate evidence, including non-topological row order.
use Role::*;
use unison::{Bone, Skeleton, chains::*};

mod support;
use support::LIMITS;

fn row(role: Role, mass: f64, shared: f64) -> Evidence {
    Evidence { role, mass, shared }
}
fn forest(parents: &[Option<usize>]) -> Skeleton {
    Skeleton::new(
        parents
            .iter()
            .map(|&parent| Bone {
                parent,
                ..Bone::default()
            })
            .collect(),
    )
    .unwrap()
}

#[test]
fn weightless_trunk_separates_a_free_strand_from_a_helper() {
    let rig = forest(&[Some(3), Some(4), Some(1), Some(4), Some(5), None]);
    let rows = [
        row(Unknown, 3., 0.),
        row(Unknown, 1., 1.),
        row(Unknown, 1., 0.25),
        row(Unknown, 1., 1.),
        row(Unknown, LIMITS.fork_mass, 0.),
        row(Body(17), 3., 0.),
    ];
    let chains = Chains::analyze(&rig, &rows, LIMITS).unwrap();
    let groups = chains.groups();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].status, Status::Fork);
    assert_eq!(groups[1].members, [3, 0]);
    assert_eq!(groups[1].anchor, Some(5));
    assert_eq!(groups[1].region, Some(17));
    assert_eq!(groups[1].status, Status::Free);
    assert_eq!(groups[1].shared_fraction, Some(0.25));
    assert_eq!(groups[2].status, Status::BodyHelper);
    assert_eq!(groups[2].shared_fraction, Some(0.625));
}

#[test]
fn support_and_structural_boundaries_precede_weight_evidence() {
    let rig = forest(&[
        None,
        Some(0),
        Some(1),
        Some(1),
        Some(0),
        Some(4),
        Some(0),
        Some(0),
        None,
    ]);
    let skirt = Strand(Kind::Skirt);
    let rows = [
        row(Body(2), 2., 0.),
        row(Unknown, 1., 0.),
        row(Protected, 0., 0.),
        row(Unknown, 1., 0.5),
        row(skirt, 1., 0.),
        row(Body(3), 1., 0.),
        row(skirt, LIMITS.min_mass, 0.),
        row(skirt, 1., 0.50001),
        row(Unknown, 1., 0.),
    ];
    let chains = Chains::analyze(&rig, &rows, LIMITS).unwrap();
    let statuses: Vec<_> = chains.groups().iter().map(|g| (g.root, g.status)).collect();
    use Status::*;
    assert_eq!(
        statuses,
        [
            (1, Blocked),
            (3, Free),
            (4, Blocked),
            (6, Unweighted),
            (7, BodyHelper),
            (8, Unanchored)
        ]
    );
}

#[test]
fn invalid_weight_inputs_and_overflow_are_errors() {
    let rig = forest(&[None, Some(0), Some(1)]);
    let body = row(Body(1), 1., 0.);
    let tip = row(Unknown, 0., 0.);
    let run = |rows: &[Evidence], limits| Chains::analyze(&rig, rows, limits).unwrap_err();
    assert_eq!(run(&[], LIMITS), ChainError::Length);
    for invalid in [
        row(Unknown, -1., 0.),
        row(Unknown, f64::INFINITY, 0.),
        row(Unknown, 1., f64::NAN),
        row(Unknown, 0., 0.1),
        row(Unknown, 2., 1.1),
    ] {
        assert_eq!(run(&[body, invalid, tip], LIMITS), ChainError::Evidence(1));
    }
    let huge = row(Unknown, f64::MAX, 0.);
    assert_eq!(run(&[body, huge, huge], LIMITS), ChainError::Overflow(1));
    assert_eq!(
        run(
            &[body, tip, tip],
            Limits {
                max_shared: f64::NAN,
                ..LIMITS
            }
        ),
        ChainError::Limits
    );
}

#[test]
fn deep_weighted_path_needs_no_recursion() {
    let mut parents: Vec<_> = (1..50_000).map(Some).collect();
    parents.push(None);
    let rig = forest(&parents);
    let mut rows = vec![row(Unknown, 1., 0.); parents.len()];
    *rows.last_mut().unwrap() = row(Body(0), 1., 0.);
    let chains = Chains::analyze(&rig, &rows, LIMITS).unwrap();
    // The body root supports the strand but contributes no strand mass.
    assert_eq!(chains.groups()[0].mass, (parents.len() - 1) as f64);
    assert_eq!(chains.groups().len(), 1);
}
