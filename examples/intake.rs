//! A synthetic session batch with a detached strand, a host vote and
//! aliases on the source. Run with cargo run --example intake.

use unison::{
    Bone, Reason, Rest, Skeleton,
    chains::{Evidence, Kind, Limits, Role},
    intake::{Assessment, Decision, Intake, Method, ReachRules, Rules, Vote},
};

fn joint(label: &str, parent: Option<usize>, x: f64, z: f64) -> Bone {
    Bone {
        name: Some(label.into()),
        parent,
        rest: Some(Rest {
            head: [x, 0., z],
            basis: None,
        }),
    }
}

// The adapter can use these categories in its existing answer. Preserve
// review rows separately before any edits or weight processing.
fn category(row: &Decision, radius: f64) -> Option<&'static str> {
    let Decision::Match {
        method, distance, ..
    } = row
    else {
        return None;
    };
    Some(match method {
        Method::Swing | Method::Cloth | Method::SelectedPath(_) => "Chain",
        Method::Ancestor(_) => "Nearest",
        Method::Direct(Reason::NearestOnLimb) if distance.is_some_and(|d| d > radius) => "Nearest",
        _ => "Word",
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let target = Skeleton::new(vec![
        joint("neck", None, 0., 1.),
        joint("head", Some(0), 0., 1.25),
        joint("hair 1.1", Some(1), 0.25, 1.25),
        joint("hair 1.2", Some(2), 0.25, 1.),
    ])?;
    let head = Role::Body(0);
    let hair = Role::Strand(Kind::Hair);
    let evidence = [head, head, hair, hair].map(|role| Evidence {
        role,
        mass: 1.,
        shared: 0.,
    });
    let rules = Rules {
        radius: 0.03,
        min_drop: 0.5,
        weights: Limits {
            min_mass: 1e-9,
            fork_mass: 1e-6,
            max_shared: 0.5,
        },
    };
    let session = Intake::new(&target, &evidence, rules)?;

    let source = Skeleton::new(vec![
        joint("neck", None, 0., 1.),
        joint("head", Some(0), 0., 1.25),
        joint("頭", Some(1), 0., 1.25),
        joint("local A", None, 0.25, 1.25),
        joint("local B", Some(3), 0.25, 0.75),
    ])?;
    let view = session.prepare(&source, &[])?;
    assert_eq!(view.representatives(), [0, 1, 1, 3, 4]);

    // The host sums weights on the representative per vertex, then
    // measures loose-root votes and shared mass on the effective rig.
    let attached = view.with_votes(&[Vote {
        root: 3,
        holder: 1,
        mass: 1.,
    }])?;
    let rows = attached.evidence(
        &[head, head, head, Role::Unknown, Role::Unknown],
        &[1., 2., 0., 1., 1.],
        |joint, anchor| matches!((joint, anchor), (3 | 4, 1)).then_some(0.),
    )?;
    let result = attached.resolve(&rows)?;
    assert_eq!(result.rows[1], result.rows[2]);
    assert_eq!(category(&result.rows[3], rules.radius), Some("Chain"));
    let reach = result.reach[0].assess(ReachRules {
        max_ratio: 1.5,
        min_displacement: 1e-4,
        boundary: Some(1.),
        fallback: Some(Kind::Hair),
    })?;
    assert_eq!(reach, Assessment::Long(Kind::Hair));
    for (i, row) in result.rows.iter().enumerate() {
        println!("row {i}  {:?}  {row:?}", category(row, rules.radius));
    }
    println!("strand 3  {reach:?}");
    Ok(())
}
