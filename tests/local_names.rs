//! Chain addresses stay local even when a destination can render them.
use unison::{
    Bone, Skeleton,
    chains::Kind,
    naming::{
        ChainNumbers, ChainRule, CompiledProfile, FormatError, NameResolution, NamingProfile,
        RenameIssue, RenameOptions, RenamePlan, Side, profiles,
    },
};

fn convention(pattern: &str) -> NamingProfile {
    let mut profile = NamingProfile::builder("Plumes").sides("左", "右");
    profile.ignore_ascii_case = Some(true);
    profile.chains.insert(
        "hair".into(),
        ChainRule {
            name: "Plume".into(),
            pattern: pattern.into(),
            unsided: None,
            kind: Some(Kind::Hair),
        },
    );
    profile
}
fn destination() -> CompiledProfile {
    convention("{side}{name}-{index:02}-of-{chain:03}")
        .compile()
        .unwrap()
}

#[test]
fn address_preserves_both_numbers_side_and_family() {
    let src = profiles::default();
    let dst = destination();
    for (name, expected, chain, joint, side) in [
        ("hair 3.2.L", "左Plume-02-of-003", 3, 2, Side::Left),
        (
            "hair 1000.101.R",
            "右Plume-101-of-1000",
            1000,
            101,
            Side::Right,
        ),
        (
            "hair 4294967295.4294967295.R",
            "右Plume-4294967295-of-4294967295",
            u32::MAX,
            u32::MAX,
            Side::Right,
        ),
    ] {
        let row = src.analyze_label(name);
        let address = row.address().unwrap();
        assert_eq!(address.family.as_str(), "hair");
        assert_eq!(address.numbers, ChainNumbers { chain, joint });
        assert_eq!(address.side, Some(side));
        assert_eq!(row.chain, Some(Kind::Hair));
        assert_eq!(
            src.format(row.resolution.unique().unwrap()),
            Err(FormatError::Segment)
        );
        assert_eq!(dst.format_local(&address).unwrap(), expected);
        let parsed = dst
            .analyze_label(&expected.to_ascii_uppercase())
            .address()
            .unwrap();
        assert_eq!(parsed, address);
        assert_eq!(src.format_local(&parsed).unwrap(), name);
    }
    for (name, kind) in [
        ("face 1.2", None),
        ("cloth 2.3", Some(Kind::Cloth)),
        ("skirt 1.3", Some(Kind::Skirt)),
    ] {
        let row = src.analyze_label(name);
        let address = row.address().unwrap();
        assert!(address.side.is_none());
        assert_eq!(src.format_local(&address).unwrap(), name);
        assert_eq!(row.chain, kind);
        assert_eq!(row.blocked(), kind.is_none());
    }
}

#[test]
fn invalid_addresses_cannot_match_by_spelling() {
    for name in [
        "hair 1.",
        "hair 1.1.1",
        "hair 1.0.L",
        "hair 0.1",
        "hair 01.1",
        "hair -1.2",
        "hair 2.2.Z",
        "hair 4294967296.1",
        "hair 1.4294967296",
        "hair 1.00000000001",
    ] {
        let row = profiles::default().analyze_label(name);
        assert!(row.blocked(), "{name}");
        assert!(row.address().is_none());
    }
    for pattern in [
        "{name}{index}",
        "{chain}.{chain}{name}",
        "{name}{chain}{index}",
        "{name}{chain}2.{index}",
        "{name}{chain}.{index:00}",
        "{name}{chain:011}.{index}",
        "{name}{chain}.{index}.{chain}",
    ] {
        assert!(convention(pattern).compile().is_err(), "{pattern}");
    }
    assert!(destination().analyze_label("左Plume-2-of-003").blocked());
}

#[test]
fn alternative_meanings_are_preserved_and_prevent_lossy_translation() {
    let mut p = convention("{name} {chain}.{index}");
    let other = ChainRule {
        pattern: "{name} {index}.{chain}".into(),
        ..p.chains["hair"].clone()
    };
    p.chains.insert("tail".into(), other);
    let p = p.compile().unwrap();
    let row = p.analyze_label("Plume 1.2");
    assert!(matches!(row.resolution, NameResolution::Ambiguous(_)));
    assert!(row.address().is_none());
    assert_eq!(
        row.evidence[0].numbers,
        Some(ChainNumbers { chain: 1, joint: 2 })
    );
    assert_eq!(
        row.evidence[1].numbers,
        Some(ChainNumbers { chain: 2, joint: 1 })
    );
    let address = profiles::default()
        .analyze_label("hair 1.2")
        .address()
        .unwrap();
    assert_eq!(p.format_local(&address), Err(FormatError::Conflict));
}

#[test]
fn rename_orders_use_complete_addresses_and_preserve_collisions() {
    let rig = Skeleton::new(
        [
            "hair 3.1.L",
            "hair 3.2.L",
            "hair 4.1.L",
            "hair 4.1.L",
            "hair 1.1",
            "左Plume-01-of-003",
        ]
        .map(Bone::named)
        .to_vec(),
    )
    .unwrap();
    let plan = RenamePlan::build(
        &rig,
        profiles::default(),
        &destination(),
        &RenameOptions::default(),
    );
    assert_eq!(plan.order, [1]);
    assert_eq!(plan.rows[1].proposed.as_deref(), Some("左Plume-02-of-003"));
    assert_eq!(plan.rows[0].issue, Some(RenameIssue::Occupied));
    for i in [2, 3] {
        assert_eq!(plan.rows[i].issue, Some(RenameIssue::Duplicate));
    }
    assert_eq!(
        plan.rows[4].issue,
        Some(RenameIssue::Format(FormatError::Unsupported))
    );
}

#[cfg(feature = "toml")]
#[test]
fn author_can_define_local_numbers_in_a_file() {
    let p = NamingProfile::from_toml(
        r#"
version=1
name="Wings"
[chains.feather]
name="Wing"
pattern="{name}_{chain:02}_{index:02}.{side}"
unsided="{name}_{chain:02}_{index:02}"
kind="cloth"
"#,
    )
    .unwrap()
    .compile()
    .unwrap();
    for name in ["Wing_01_15.R", "Wing_01_15"] {
        let row = p.analyze_label(name);
        assert_eq!(row.chain, Some(Kind::Cloth));
        assert_eq!(p.format_local(&row.address().unwrap()).unwrap(), name);
    }
}

#[test]
fn local_families_cannot_supply_anatomical_pose_landmarks() {
    use unison::pose::{Binding, limbs};
    let mut profile = profiles::default().definition().clone();
    let hair = profile.chains.remove("hair").unwrap();
    profile.bones.remove("foot");
    profile.chains.insert("foot".into(), hair);
    let bones = ["thigh.L", "calf.L", "hair 2.1.L"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Bone {
            parent: i.checked_sub(1),
            ..Bone::named(name)
        })
        .collect();
    let rig = profile
        .compile()
        .unwrap()
        .analyze_owned(Skeleton::new(bones).unwrap());
    // An explicit binding still does not declare this strand a foot.
    assert!(
        limbs(
            &rig,
            &[Binding::Match(0), Binding::Match(1), Binding::Match(2)]
        )
        .unwrap()
        .is_empty()
    );
}
