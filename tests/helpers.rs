//! Joint helper structure must survive spelling changes and collisions.
use unison::{
    Bone, Matcher, Outcome, Reason, Skeleton, Twists,
    naming::{FormatError, Helper, HelperPlacement, NameReview, NamingProfile, Side, profiles},
};

fn editor() -> NamingProfile {
    let mut p = NamingProfile::builder("Editor").sides("Left", "Right");
    p.helpers.insert("knee".into(), "Hinge".into());
    p.helper_format
        .insert("front".into(), "{side}_{name}_A".into());
    p.helper_format
        .insert("numbered".into(), "{side}_{name}_{index:02}".into());
    p
}

#[test]
fn all_placements_are_distinct_on_both_sides() {
    let p = profiles::default();
    for joint in ["hip", "knee", "ankle", "shoulder", "elbow", "wrist"] {
        for (marker, side) in [("L", Side::Left), ("R", Side::Right)] {
            for (suffix, placement) in [
                ("front", HelperPlacement::Front),
                ("mid", HelperPlacement::Mid),
                ("back", HelperPlacement::Back),
                ("helper 4", HelperPlacement::Numbered(4)),
            ] {
                let label = format!("{joint} {suffix}.{marker}");
                let row = p.analyze_label(&label);
                let id = row.resolution.unique().unwrap();
                assert_eq!(
                    id.helper(),
                    Some(Helper {
                        joint,
                        side,
                        placement
                    })
                );
                assert_eq!(p.format(id).unwrap(), label);
                assert!(row.direct_only);
            }
        }
    }
}

#[test]
fn custom_joint_spellings_match_by_joint_placement_and_side() {
    let p = editor().compile().unwrap();
    let rig = |labels: [&str; 3]| Skeleton::new(labels.map(Bone::named).to_vec()).unwrap();
    let src =
        profiles::default().analyze_owned(rig(["knee front.L", "knee helper 1.R", "knee back.L"]));
    let dst = p.analyze_owned(rig(["Right_Hinge_01", "Right_Hinge_A", "Left_Hinge_A"]));
    let rows = Matcher::from_named(&dst)
        .correspond_named(&src, &[], Twists::Defer)
        .unwrap();
    assert_eq!(
        rows[0],
        Outcome::Matched {
            target: 2,
            reason: Reason::Alias
        }
    );
    assert_eq!(
        rows[1],
        Outcome::Matched {
            target: 0,
            reason: Reason::Alias
        }
    );
    assert!(matches!(rows[2], Outcome::Unresolved { .. }));
    assert_eq!(
        p.format(src.rows()[2].resolution.unique().unwrap()),
        Err(FormatError::Unsupported)
    );
    let mut invalid = editor();
    invalid
        .helper_format
        .insert("other".into(), "{name}.{side}".into());
    assert!(invalid.compile().is_err());
    let mut conflict = editor();
    conflict
        .helper_format
        .insert("back".into(), "{side}_{name}_A".into());
    let conflict = conflict.compile().unwrap();
    assert_eq!(
        conflict.analyze_label("Left_Hinge_A").review,
        Some(NameReview::Ambiguous)
    );
    assert_eq!(
        conflict.format(src.rows()[0].resolution.unique().unwrap()),
        Err(FormatError::Conflict)
    );
}
