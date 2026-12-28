//! Hold two points while a shared joint turns. Uses the public Unison API only.
use unison::{
    Bone, Matcher, Rest, Skeleton, Twists,
    pose::{Affine, Binding, ContactPlan, Plan, Workspace},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // All heads are in the same model frame. Both branches share a pivot.
    let joint = |name: &str, parent, head| Bone {
        parent,
        rest: Some(Rest { head, basis: None }),
        ..Bone::named(name)
    };
    let source = Skeleton::new(vec![
        joint("chest", None, [0., 0., 0.]),
        joint("DEF-forearm.L", Some(0), [0., 0., 0.4]),
        joint("DEF-hand.L", Some(1), [0.3, 0., 0.4]),
        joint("DEF-forearm.R", Some(0), [0., 0., 0.4]),
        joint("DEF-hand.R", Some(3), [-0.3, 0., 0.4]),
    ])?;
    let target = Skeleton::new(vec![
        Bone::named("RightHand"),
        Bone::named("LeftHand"),
        Bone::named("RightForeArm"),
        Bone::named("LeftForeArm"),
        Bone::named("Chest"),
    ])?;
    let preview = Matcher::new(&target).correspond(&source, &[], Twists::Defer)?;
    let bindings = preview
        .iter()
        .map(|row| row.structural_target().map(Binding::Match))
        .collect::<Option<Vec<_>>>()
        .ok_or("review unresolved drivers before solving contacts")?;
    let fk = Plan::new(&source, &target, &bindings, &[])?;
    let hands = [2, 4]; // Left and right hand indices in the source.
    // Aim for one micrometre of error with at most 24 updates per frame.
    let plan = ContactPlan::new(fk, 0, &hands, 1e-6, 24)?;
    let mut work = Workspace::default();

    // Replace these identity deltas with the evaluated target pose per frame.
    let now = vec![Some(Affine::IDENTITY); target.bones().len()];
    let left = Some([0.3, 0.24, 0.32]);
    let right = Some([-0.3, 0.24, 0.32]);
    for goals in [[left, right], [left, None]] {
        plan.pose_into(&now, &goals, &mut work)?;
        let reports = work.contacts();
        for (i, joint) in hands.into_iter().enumerate() {
            assert_eq!(reports[i].is_some(), goals[i].is_some());
            if let Some(report) = reports[i] {
                assert!(report.reached, "contact {i} missed by {} m", report.error);
                let head = work.transforms()[joint].apply(plan.pivots()[joint]);
                println!("Contact {i} at {head:?}");
            }
        }
    }
    Ok(())
}
