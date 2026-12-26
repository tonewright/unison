//! Two independent consumers of the same synthetic rigs. Run with
//! `cargo run --example consumers`.

use unison::{Bone, Choice, MatchError, Matcher, Outcome, Reason, Skeleton, Twists};

// The native session can retain the target and reuse this lookup for a batch.
// Keep all rows for the editor, including choices that still need review.
fn maestro_preview(
    lookup: &Matcher<'_>,
    source: &Skeleton,
    choices: &[Choice],
) -> Result<Vec<Outcome>, MatchError> {
    lookup.correspond(source, choices, Twists::Limb)
}

// A conversion planner can group source indices by destination, keeping
// collisions visible before deciding which single joint should drive a pose.
fn borrow_groups(source: &Skeleton, target: &Skeleton) -> Result<Vec<Vec<usize>>, MatchError> {
    let rows = Matcher::new(target).correspond(source, &[], Twists::Defer)?;
    let mut groups = vec![Vec::new(); target.bones().len()];
    for (source_index, row) in rows.iter().enumerate() {
        if let Outcome::Matched { target, .. } = row {
            groups[*target].push(source_index);
        }
    }
    Ok(groups)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rig = |names: &[&str]| Skeleton::new(names.iter().copied().map(Bone::named).collect());
    let source = rig(&["左足", "足D.L", "neck", "腕捩1.L"])?;
    let target = rig(&["neck", "upper arm.L", "thigh.L", "neck"])?;

    let lookup = Matcher::new(&target);
    let preview = maestro_preview(&lookup, &source, &[])?;
    assert_eq!(
        preview[2],
        Outcome::Ambiguous {
            candidates: vec![0, 3],
            reason: Reason::Exact
        }
    );
    assert_eq!(
        preview[3],
        Outcome::Matched {
            target: 1,
            reason: Reason::Limb
        }
    );
    let revised = maestro_preview(
        &lookup,
        &source,
        &[Choice::Pair {
            source: 2,
            target: 3,
        }],
    )?;
    assert_eq!(
        revised[2],
        Outcome::Matched {
            target: 3,
            reason: Reason::Override
        }
    );

    let groups = borrow_groups(&source, &target)?;
    assert_eq!(groups, [vec![], vec![], vec![0, 1], vec![]]);
    Ok(())
}
