//! Rename previews preserve originals and flag unsafe destinations.
use unison::{Bone, Skeleton, naming::*};

fn convention(names: &[&str]) -> CompiledProfile {
    names
        .iter()
        .enumerate()
        .fold(NamingProfile::builder("p"), |p, (i, name)| {
            p.bone(&format!("part{i}"), name)
        })
        .compile()
        .unwrap()
}
fn plan(labels: &[&str], to: &[&str], protected: Vec<usize>) -> RenamePlan {
    let rig = Skeleton::new(
        labels
            .iter()
            .map(|s| Bone::named(format!("{s}.L")))
            .collect(),
    )
    .unwrap();
    let before = rig.clone();
    let result = RenamePlan::build(
        &rig,
        &convention(&["A", "B", "C", "D"]),
        &convention(to),
        &RenameOptions { protected },
    );
    assert_eq!(rig, before);
    result
}

#[test]
fn order_vacates_names_and_propagates_blockers() {
    let inputs = ["A", "B", "C", "D"];
    let dest = ["B", "C", "E", "D"];
    let safe = plan(&inputs, &dest, vec![]);
    assert_eq!(safe.order, [2, 1, 0]);
    assert!(safe.rows.iter().all(|r| r.issue.is_none()));
    assert_eq!(safe.rows[1].original.as_deref(), Some("B.L"));
    assert_eq!(safe.rows[1].proposed.as_deref(), Some("C.L"));
    let blocked = plan(&inputs, &dest, vec![2]);
    assert!(blocked.order.is_empty());
    assert_eq!(blocked.rows[2].issue, Some(RenameIssue::Protected));
    for i in [0, 1] {
        assert_eq!(blocked.rows[i].issue, Some(RenameIssue::Occupied))
    }
    let occupied = plan(&["A", "B", "C", "E"], &dest, vec![]);
    assert_eq!(occupied.rows[3].issue, Some(RenameIssue::Unknown));
    assert!(occupied.order.is_empty());
}

#[test]
fn cycles_and_duplicate_targets_are_reviewable() {
    let cycle = plan(&["B", "C", "D", "A"], &["B", "C", "A", "E"], vec![]);
    assert_eq!(cycle.order, [2]);
    for i in [0, 1, 3] {
        assert_eq!(cycle.rows[i].issue, Some(RenameIssue::Cycle))
    }
    let dupe = plan(&["A", "A", "C"], &["B", "C"], vec![]);
    assert_eq!(
        dupe.rows[2].issue,
        Some(RenameIssue::Format(FormatError::Unsupported))
    );
    for i in [0, 1] {
        assert_eq!(dupe.rows[i].issue, Some(RenameIssue::Duplicate))
    }
    let swap = plan(&["A", "B"], &["B", "A"], vec![]);
    assert!(
        swap.rows
            .iter()
            .all(|r| r.issue == Some(RenameIssue::Cycle))
    );
}

#[test]
fn long_numbered_dependency_chain_stays_off_the_stack() {
    let n = 10_000;
    let rig = Skeleton::new(
        (1..=n)
            .map(|i| Bone::named(format!("joint {i}.L")))
            .collect(),
    )
    .unwrap();
    let profile = |offset| {
        NamingProfile::builder("digits")
            .rule(
                "joint",
                BoneRule {
                    numbered: true,
                    offset,
                    ..BoneRule::new("joint")
                },
            )
            .compile()
            .unwrap()
    };
    let result = RenamePlan::build(&rig, &profile(0), &profile(-1), &RenameOptions::default());
    assert!(result.order.into_iter().eq((0..n).rev()));
}
