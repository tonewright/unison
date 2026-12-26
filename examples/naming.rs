//! Preview cross-convention matches and renames without changing either rig.
use unison::{
    Bone, Matcher, Outcome, Reason, Skeleton, Twists,
    naming::{NamingProfile, RenameOptions, RenamePlan, profiles},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let studio = NamingProfile::builder("Studio")
        .sides("L", "R")
        .sided_format("BN_{side}_{name}")
        .bone("upper_arm", "UpperArm")
        .alias("upper_arm", "ArmUpper")
        .compile()?;

    let source = Skeleton::new(vec![
        Bone::named("BN_L_ArmUpper"),
        Bone::named("BN_R_UpperArm"),
    ])?;
    let target = Skeleton::new(vec![
        Bone::named("DEF-upper_arm.R"),
        Bone::named("DEF-upper_arm.L"),
    ])?;
    let a = studio.analyze(&source);
    let b = profiles::rigify().analyze(&target);
    let matcher = Matcher::from_named(&b);
    let rows = matcher.correspond_named(&a, &[], Twists::Defer)?;
    assert_eq!(
        rows[0],
        Outcome::Matched {
            target: 1,
            reason: Reason::Alias
        }
    );
    assert_eq!(a.rows()[0].evidence[0].alias, Some(0));

    let plan = RenamePlan::from_named(&a, profiles::rigify(), &RenameOptions::default());
    assert_eq!(plan.order, [0, 1]);
    for i in plan.order {
        println!(
            "{} -> {}",
            source.bones()[i].name.as_deref().unwrap(),
            plan.rows[i].proposed.as_deref().unwrap()
        );
    }
    Ok(())
}
