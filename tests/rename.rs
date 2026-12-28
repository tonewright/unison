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

#[test]
fn studio_round_trip_keeps_roles_and_surfaces_irregular_forms() {
    let labels = [
        ("hips", "BN_Root"),
        ("pelvis", "BN_Pelvis"),
        ("neck", "BN_Neck"),
        ("neck 2", "BN_Neck_02"),
        ("thigh twist 3.L", "BN_L_FemurRoll_03"),
        ("calf twist 1.R", "BN_R_ShinRoll_01"),
        ("knee mid.L", "BN_L_Knee_M"),
        ("wrist helper 2.R", "BN_R_Wrist_H02"),
        ("hair 12.3.L", "BN_L_Lock_03_C12"),
        ("face 4.1", "BN_Face_01_C04"),
    ];
    let src = profiles::default();
    let dst = profiles::studio();
    let rig = Skeleton::new(
        labels
            .iter()
            .map(|(name, _)| Bone::named(*name))
            .chain([Bone::named("upper arm twist 1 2")])
            .collect(),
    )
    .unwrap();
    let plan = RenamePlan::build(&rig, src, dst, &RenameOptions::default());
    assert_eq!(plan.order.len(), labels.len());
    for (row, (from, to)) in plan.rows.iter().zip(labels) {
        assert_eq!(row.original.as_deref(), Some(from));
        assert_eq!(row.proposed.as_deref(), Some(to));
        assert_eq!(src.translate(&dst.analyze_label(to)).unwrap(), from);
    }
    let last = plan.rows.last().unwrap();
    assert_eq!(last.original.as_deref(), Some("upper arm twist 1 2"));
    assert_eq!(last.issue, Some(RenameIssue::UnsupportedForm));
    assert!(last.proposed.is_none());
}

#[test]
fn shared_role_keys_cannot_silently_change_limb_or_strand_kind() {
    let mut profile = profiles::studio().definition().clone();
    profile.chains.get_mut("hair").unwrap().kind = None;
    profile.bones.get_mut("thigh_twist").unwrap().twist_of = Some("calf".into());
    let dst = profile.compile().unwrap();
    for label in ["hair 1.2.L", "thigh twist 2.R"] {
        let row = profiles::default().analyze_label(label);
        assert_eq!(
            dst.translate(&row),
            Err(RenameIssue::Format(FormatError::Conflict))
        );
    }
}

#[test]
fn every_small_rename_order_is_safe_and_complete() {
    // All four distinct destinations selected from five names, with every
    // subset of source rows protected. Compare with repeated free-name scans.
    let labels = ["A", "B", "C", "D"];
    let pool = ["A", "B", "C", "D", "E"];
    for perm in 0..(5 * 4 * 3 * 2) {
        let mut code = perm;
        let mut available = pool.to_vec();
        let dest = std::array::from_fn::<_, 4, _>(|_| {
            let n = available.len();
            let next = available.remove(code % n);
            code /= n;
            next
        });
        for mask in 0..(1 << labels.len()) {
            let protected = (0..labels.len()).filter(|i| mask & (1 << i) != 0).collect();
            let plan = plan(&labels, &dest, protected);
            let mut actual = labels;
            for &i in &plan.order {
                assert!(plan.rows[i].issue.is_none());
                assert!(!actual.contains(&dest[i]));
                actual[i] = dest[i];
            }
            let mut expected = labels;
            while let Some(i) =
                (0..labels.len()).find(|&i| mask & (1 << i) == 0 && !expected.contains(&dest[i]))
            {
                expected[i] = dest[i];
            }
            assert_eq!(actual, expected, "{dest:?}, mask {mask}");
        }
    }
}

#[test]
fn all_claimants_of_an_occupied_duplicate_name_stay_blocked() {
    let moves = plan(&["A", "A", "B", "B", "A", "C"], &["B", "D", "A"], vec![]);
    assert!(moves.order.is_empty());
    for row in &moves.rows[..5] {
        assert_eq!(row.issue, Some(RenameIssue::Duplicate));
    }
    assert_eq!(moves.rows[5].issue, Some(RenameIssue::Occupied));
}
