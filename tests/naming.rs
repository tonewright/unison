//! Profile parsing, evidence and cross-convention correspondence.
use unison::{Bone, Choice, Gap, Matcher, Outcome, Reason, Skeleton, Twists, naming::*};

fn rig(labels: &[&str]) -> Skeleton {
    Skeleton::new(labels.iter().map(|s| Bone::named(*s)).collect()).unwrap()
}
fn id(role: &str, side: Option<Side>, segment: Option<u32>) -> BoneIdentity {
    BoneIdentity {
        role: BoneRole::new(role),
        side,
        segment,
    }
}
fn parse(p: &CompiledProfile, name: &str) -> BoneIdentity {
    p.parse(name)
        .unique()
        .unwrap_or_else(|| panic!("unrecognized {name}"))
        .clone()
}

#[test]
fn conventions_share_identities_and_emit_preferred_spelling() {
    use profiles::*;
    let arm = id("upper_arm", Some(Side::Left), None);
    for (profile, expected) in [
        (unison(), "upper arm.L"),
        (generic(), "UpperArm.L"),
        (mixamo(), "mixamorig:LeftArm"),
        (rigify(), "DEF-upper_arm.L"),
        (mmd(), "左腕"),
        (legacy(), "upper arm.L"),
    ] {
        assert_eq!(parse(profile, expected), arm);
        assert_eq!(profile.format(&arm).unwrap(), expected);
    }
    assert_eq!(parse(legacy(), "avatar:mixamorig:LeftArm"), arm);
    assert_eq!(parse(generic(), "aRm.l"), arm);
    assert_eq!(
        parse(rigify(), "DEF-spine.001"),
        parse(mixamo(), "mixamorig:Spine")
    );
    assert_eq!(parse(mmd(), "右親指0"), parse(rigify(), "DEF-thumb.01.R"));
    assert_eq!(parse(mmd(), "右手捩").segment, Some(4));
    assert_eq!(rigify().parse("MCH-arm.L"), NameResolution::Protected);
    assert_eq!(literal().parse("左腕"), NameResolution::Unknown);
    assert_eq!(generic().parse("  "), NameResolution::Unnamed);
}

#[test]
fn numbered_unicode_aliases_and_checked_inverse() {
    let mut p = NamingProfile::builder("Bird").sides("左", "右");
    p.format.numbered = Some("鳥:{name}-{index:02}_{side}".into());
    let p = p
        .rule(
            "wing_primary",
            BoneRule {
                numbered: true,
                offset: 1,
                ..BoneRule::new("羽")
            },
        )
        .alias("wing_primary", "Primary")
        .compile()
        .unwrap();
    for n in [1, 2, 10, 11, 101, u32::MAX] {
        let identity = id("wing_primary", Some(Side::Right), Some(n));
        assert_eq!(parse(&p, &p.format(&identity).unwrap()), identity);
    }
    let (result, hits) = p.explain("鳥:Primary-00_左");
    assert_eq!(hits[0].alias, Some(0));
    assert_eq!(hits[0].rule.as_str(), "wing_primary");
    assert_eq!(p.format(result.unique().unwrap()).unwrap(), "鳥:羽-00_左");
    for invalid in [
        "0",
        "000",
        "-1",
        "4294967295",
        "4294967296",
        "00000000001",
        "０１",
    ] {
        assert_eq!(
            p.parse(&format!("鳥:羽-{invalid}_左")),
            NameResolution::Unknown
        )
    }
    assert_eq!(
        p.format(&id("wing_primary", Some(Side::Right), None)),
        Err(FormatError::Segment)
    );
    assert_eq!(
        p.format(&id("wing_primary", None, Some(1))),
        Err(FormatError::Unsupported)
    );
}

#[test]
fn inheritance_is_explicit_validated_and_deterministic() {
    let mut base = NamingProfile::builder("base")
        .sides("Left", "Right")
        .sided_format("{side}_{name}")
        .bone("foot", "Foot")
        .bone("hand", "Palm");
    base.protected.push("Left_Foot".into());
    let mut child = NamingProfile::builder("child").bone("hand", "Hand");
    child.extends = Some("base".into());
    let p = child.compile_with(std::slice::from_ref(&base)).unwrap();
    assert_eq!(p.parse("Left_Palm"), NameResolution::Unknown);
    assert_eq!(p.parse("Left_Foot"), NameResolution::Protected);
    assert_eq!(parse(&p, "Right_Hand").role.as_str(), "hand");
    assert_eq!(parse(&p, "Right_Foot").role.as_str(), "foot");
    assert!(matches!(child.compile(), Err(ProfileError::Missing(_))));
    assert!(matches!(
        child.compile_with(&[base.clone(), base.clone()]),
        Err(ProfileError::Duplicate(_))
    ));
    base.extends = Some("child".into());
    assert!(matches!(
        child.compile_with(&[base]),
        Err(ProfileError::Cycle(_))
    ));
}

#[test]
fn invalid_rules_are_diagnosed_before_lookup() {
    for bad in [
        "{name}",
        "{side}{side}{name}",
        "{side}{name}{foo}",
        "{side}{name}{",
        "{side}{name}}",
        "{side}{index}",
    ] {
        assert!(matches!(
            NamingProfile::builder("x").sided_format(bad).compile(),
            Err(ProfileError::Pattern(_))
        ));
    }
    for bad in [
        "{name}{index:00}{side}",
        "{name}{index:011}{side}",
        "{name}1{index}{side}",
        "{name}{index}1{side}",
    ] {
        let rule = BoneRule {
            numbered: true,
            pattern: Some(bad.into()),
            ..BoneRule::new("Roll")
        };
        assert!(matches!(
            NamingProfile::builder("x").rule("test", rule).compile(),
            Err(ProfileError::Pattern(_))
        ));
    }
    assert!(
        NamingProfile::builder("x")
            .alias("missing", "foo")
            .compile()
            .is_err()
    );
    let bad = BoneRule {
        twist_of: Some("missing".into()),
        ..BoneRule::new("Roll")
    };
    assert!(
        NamingProfile::builder("x")
            .rule("roll", bad)
            .compile()
            .is_err()
    );
    let mut p = NamingProfile::builder("x").sides("A", "a");
    p.ignore_ascii_case = Some(true);
    assert!(p.compile().is_err());
}

#[test]
fn ties_distinguish_declarations_from_target_rows_and_manual_choices_win() {
    let p = NamingProfile::builder("source")
        .bone("b", "Part")
        .bone("a", "Part")
        .alias("a", "Part")
        .compile()
        .unwrap();
    let target = NamingProfile::builder("target")
        .bone("a", "Part")
        .compile()
        .unwrap();
    let raw = rig(&["Part.L", "Part.R", "Extra", ""]);
    let a = p.analyze(&raw);
    let b = target.analyze(&raw);
    assert_eq!(a.rows()[0].evidence.len(), 3);
    let first = id("a", Some(Side::Left), None);
    assert_eq!(
        a.rows()[0].resolution,
        NameResolution::Ambiguous(vec![first.clone(), id("b", Some(Side::Left), None)])
    );
    assert_eq!(p.format(&first), Err(FormatError::Conflict));
    let matcher = Matcher::from_named(&b);
    let rows = matcher.correspond_named(&a, &[], Twists::Defer).unwrap();
    assert_eq!(
        rows[0],
        Outcome::Unresolved {
            gap: Gap::NoCandidate,
            ancestor: None
        }
    );
    assert_eq!(
        rows[2],
        Outcome::Matched {
            target: 2,
            reason: Reason::Exact
        }
    );
    assert_eq!(
        rows[3],
        Outcome::Unresolved {
            gap: Gap::Unnamed,
            ancestor: None
        }
    );
    let manual = matcher
        .correspond(
            &a,
            &[
                Choice::Pair {
                    source: 0,
                    target: 1,
                },
                Choice::Exclude(1),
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
    assert_eq!(manual[1], Outcome::Excluded);
    assert_eq!(a.bones(), raw.bones());
}

#[test]
fn same_label_different_meaning_and_opaque_unknowns_never_cross() {
    let p = NamingProfile::builder("one")
        .bone("leg", "Leg")
        .compile()
        .unwrap();
    let q = NamingProfile::builder("two")
        .bone("shin", "Leg")
        .bone("leg", "Thigh")
        .compile()
        .unwrap();
    let a = p.analyze(&rig(&["Leg.L", "Thigh.L", "Leg.L"]));
    let b = q.analyze(&rig(&["Leg.L", "Thigh.R", "Thigh.L", "Thigh.L"]));
    let rows = Matcher::new(&b).correspond(&a, &[], Twists::Defer).unwrap();
    assert_eq!(
        rows[0],
        Outcome::Ambiguous {
            reason: Reason::Alias,
            candidates: vec![2, 3]
        }
    );
    assert_eq!(
        rows[1],
        Outcome::Unresolved {
            gap: Gap::NoCandidate,
            ancestor: None
        }
    );
    assert_eq!(rows[2], rows[0]);
    let literal = profiles::literal().analyze(&rig(&["hair 1", "arm twist 2.L"]));
    assert_eq!(
        Matcher::new(&literal)
            .correspond(&literal, &[], Twists::Defer)
            .unwrap()[1],
        Outcome::Matched {
            target: 1,
            reason: Reason::Exact
        }
    );
}

#[test]
fn detection_abstains_on_ties_repeats_and_insufficient_evidence() {
    let a = profiles::mixamo();
    let b = profiles::rigify();
    let r = rig(&[
        "mixamorig:LeftArm",
        "mixamorig:LeftArm",
        "MCH-1",
        "",
        "DEF-hand.L",
    ]);
    let d = detect(&r, &[a, b], 1);
    assert_eq!(d.suggested, None);
    assert_eq!(d.scores[1].protected, 1);
    assert_eq!(detect(&r, &[a], 2).suggested, None);
    assert_eq!(detect(&r, &[b, profiles::literal()], 1).suggested, Some(0));
    assert_eq!(detect(&rig(&["unknown"]), &[a], 0).suggested, None);
}

#[cfg(feature = "toml")]
#[test]
fn author_document_is_strict_and_uses_the_same_compiler() {
    let text = include_str!("../profiles/studio.toml");
    let p = NamingProfile::from_toml(text).unwrap().compile().unwrap();
    assert_eq!(
        parse(&p, "BN_L_ArmUpper"),
        parse(profiles::mixamo(), "mixamorig:LeftArm")
    );
    assert_eq!(parse(&p, "BN_R_WingPrimary_23").segment, Some(23));
    assert_eq!(p.parse("CTRL_hand"), NameResolution::Protected);
    assert_eq!(
        p.analyze(&rig(&["BN_L_Curl_01"])).rows()[0].chain,
        Some(unison::chains::Kind::Hair)
    );
    assert!(NamingProfile::from_toml(&text.replace("aliases", "alises")).is_err());
    assert!(
        NamingProfile::from_toml(&text.replace("version = 1", "version = 2"))
            .unwrap()
            .compile()
            .is_err()
    );
}

#[test]
fn overlapping_numbered_and_literal_patterns_keep_both_meanings() {
    let p = NamingProfile::builder("p")
        .bone("fixed", "J 1")
        .rule(
            "joint",
            BoneRule {
                numbered: true,
                ..BoneRule::new("J")
            },
        )
        .compile()
        .unwrap();
    let fixed = id("fixed", Some(Side::Right), None);
    let joint = id("joint", Some(Side::Right), Some(1));
    assert_eq!(
        p.parse("J 1.R"),
        NameResolution::Ambiguous(vec![fixed.clone(), joint.clone()])
    );
    for key in [fixed, joint] {
        assert_eq!(p.format(&key), Err(FormatError::Conflict));
    }
    let mut reserved = p.definition().clone();
    reserved.protected_prefixes.push("J 1".into());
    let reserved = reserved.compile().unwrap();
    assert_eq!(reserved.parse("J 1.R"), NameResolution::Protected);
    assert_eq!(reserved.parse("J 1"), NameResolution::Protected);
    assert_eq!(parse(&reserved, "J 2.R").segment, Some(2));
}

#[test]
fn every_builtin_preferred_output_has_a_unique_inverse() {
    use profiles::*;
    for p in [
        mixamo(),
        rigify(),
        mmd(),
        generic(),
        unison(),
        legacy(),
        studio(),
    ] {
        for (key, rule) in &p.definition().bones {
            let role = rule.role.as_deref().unwrap_or(key);
            for &side in if rule.sided {
                &[Some(Side::Left), Some(Side::Right)][..]
            } else {
                &[None][..]
            } {
                for &segment in if rule.numbered {
                    &[Some(1), Some(4), Some(12)][..]
                } else {
                    std::slice::from_ref(&rule.segment)
                } {
                    let identity = id(role, side, segment);
                    let label = p
                        .format(&identity)
                        .unwrap_or_else(|e| panic!("{} {identity:?} {e}", p.name()));
                    assert_eq!(parse(p, &label), identity);
                }
            }
        }
    }
}

#[test]
fn the_default_is_the_unison_convention() {
    let default = profiles::default();
    assert!(std::ptr::eq(default, profiles::unison()));
    assert_eq!(
        parse(default, "upper arm.L"),
        id("upper_arm", Some(Side::Left), None)
    );
    assert_eq!(default.parse("LeftArm"), NameResolution::Unknown);
}

#[cfg(feature = "toml")]
#[test]
fn embedded_profiles_match_their_editable_toml() {
    use profiles::*;
    for (profile, text) in [
        (unison(), DEFAULT_TOML),
        (studio(), include_str!("../profiles/studio.toml")),
        (generic(), include_str!("../profiles/generic.toml")),
        (mixamo(), include_str!("../profiles/mixamo.toml")),
        (rigify(), include_str!("../profiles/rigify.toml")),
        (mmd(), include_str!("../profiles/mmd.toml")),
        (literal(), include_str!("../profiles/literal.toml")),
    ] {
        let loaded = NamingProfile::from_toml(text).unwrap().compile().unwrap();
        assert_eq!(loaded.definition(), profile.definition());
    }
}

#[cfg(feature = "toml")]
#[test]
fn override_only_one_spelling_in_a_file() {
    let base = profiles::default();
    let child = NamingProfile::from_toml(
        r#"
version = 1
name = "Project"
extends = "unison"
[bones.upper_arm]
name = "Bicep"
aliases = ["Arm"]
"#,
    )
    .unwrap();
    let custom = child
        .compile_with(std::slice::from_ref(base.definition()))
        .unwrap();
    assert_eq!(
        custom.format(&parse(base, "upper arm.R")).unwrap(),
        "Bicep.R"
    );
    assert_eq!(parse(&custom, "Arm.L"), parse(base, "upper arm.L"));
    assert_eq!(
        parse(&custom, "forearm twist 2.L"),
        parse(base, "forearm twist 2.L")
    );
    assert_eq!(base.parse("Bicep.R"), NameResolution::Unknown);
}

#[test]
fn indexed_candidates_keep_exact_subsets_and_untrimmed_literals() {
    let p = NamingProfile::builder("synonyms")
        .bone("joint", "Joint")
        .alias("joint", "J")
        .alias("joint", "Other")
        .compile()
        .unwrap();
    let target = p.analyze_owned(rig(&[
        "J.L", "Joint.L", "J.L", "J.L", "Joint.L ", "\u{202f}",
    ]));
    let source = p.analyze_owned(rig(&["Joint.L", "J.L", "Other.L", "Joint.L ", "\u{202f}"]));
    let matcher = Matcher::from_named(&target);
    let expected = [
        Outcome::Matched {
            target: 1,
            reason: Reason::Exact,
        },
        Outcome::Ambiguous {
            candidates: vec![0, 2, 3],
            reason: Reason::Exact,
        },
        Outcome::Ambiguous {
            candidates: vec![0, 1, 2, 3],
            reason: Reason::Alias,
        },
        Outcome::Matched {
            target: 4,
            reason: Reason::Exact,
        },
        Outcome::Unresolved {
            gap: Gap::Unnamed,
            ancestor: None,
        },
    ];
    assert_eq!(
        matcher
            .correspond_named(&source, &[], Twists::Defer)
            .unwrap(),
        expected
    );
    let manual = matcher
        .correspond_named(&source, &[Choice::Exclude(1)], Twists::Defer)
        .unwrap();
    assert_eq!(manual[1], Outcome::Excluded);
    assert_eq!(
        matcher
            .correspond_named(&source, &[], Twists::Defer)
            .unwrap(),
        expected
    );
}
