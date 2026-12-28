# Match and prepare rigs

## Preview names and overrides

1. Build one `Skeleton` per rig. Keep the original order and convert the
   [rest frames](BOUNDARIES.md#coordinates) before comparing positions.
2. Build `Matcher::new(&target)` once per target revision. Use
   `with_hierarchy()` when the parent links are reliable. A matched ancestor can
   narrow an ordinary name tie to joints on the same branch. Leave it off
   for disconnected imports.
3. Call `correspond(&source, &[], Twists::Defer)`. Each row records a match
   with a reason, an ambiguity, an unresolved gap or an exclusion.
   Several rows may select one target. Candidate indices refer to the target.
   For an unresolved joint, `ancestor` identifies the nearest matched
   **source** ancestor, if any. An ambiguous or excluded row stops the search.
4. Collect `Choice::Pair { source, target }` and `Choice::Exclude(source)`
   and pass the choices on the next call. Invalid indices, repeated choices
   for one source and invalid twist radii fail the call.

For rigs with different conventions, [analyze each rig with its own profile](NAMING.md#choose-a-convention-for-each-rig).
Reuse the resulting indices until a rig or its naming rules change.

Literal names take priority over aliases for ordinary joints. The
[matching rules](compatibility.md#direct-matcher-limits) cover labels such as
`mixamorig:LeftForeArm`, `DEF-forearm.L` and `lowerarm_l`. Unknown controls
keep their original spelling. Use `Twists::Limb` to match a twist to its
sided limb or `Twists::Nearest` with an explicit same-name radius in metres
when both rigs have aligned heads.

Keep all outcomes for review. For a pose, `Outcome::structural_target()`
filters out automatic twist destinations. The [consumer example](../examples/consumers.rs)
shows how to group matches before choosing drivers.

## Inspect weighted strands

Supply one weight summary per joint. The adapter marks body regions and
protected joints, including explicit exclusions. Unknown joints can have
local names. In this example the unnamed child shares 75% of its weight
with its parent. That exceeds the 50% limit chosen for this fixture, so
Unison classifies it as a body helper.

```rust
use unison::{Bone, Skeleton, chains::{Chains, Evidence, Limits, Role, Status}};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rig = Skeleton::new(vec![
        Bone::named("hips"),
        Bone { parent: Some(0), ..Bone::default() },
    ])?;
    let rows = [
        Evidence { role: Role::Body(7), mass: 2., shared: 0. },
        Evidence { role: Role::Unknown, mass: 1., shared: 0.75 },
    ];
    let limits = Limits { min_mass: 1e-9, fork_mass: 1e-6, max_shared: 0.5 };
    let analysis = Chains::analyze(&rig, &rows, limits)?;
    assert_eq!(analysis.groups()[0].status, Status::BodyHelper);
    Ok(())
}
```

Call `source.suggest(&target, mode)` on two analyses with aligned heads
and common region IDs. Use `Mode::Declared` for known hair and skirts.
`Mode::Intake { min_drop }` also considers unknown strands and cloth.
Review proposals separately from direct matches before applying edits.
See [the strand tests](../tests/strands.rs) for a synthetic two-rig example.

For branched hair and skirts, every source member participates. The target
uses the longest complete path by rest length. Where equally long paths
disagree, `Review::Tie(Comparison::Path, indices)` lists the possible target
joints for that source row. Shared links remain available. See
[branch tests](../tests/branches.rs) and the [reference comparison](compatibility.md#asymmetric-forks).

## Resolve a foreign rig

Build `intake::Intake::new(&target, &target_evidence, rules)` once per
target revision. Use `resolve(&source, &source_evidence, &choices)` for a
prepared rig. For disconnected imports, call `prepare` first, remap groups
through `representatives()`, supply attachment votes and measure shared
weight on the effective hierarchy. Both routes return a `Resolution` with
one decision per source joint, the groups, proposals and strand reach.

Use `Reach::assess` with host-supplied regional settings. A long strand
can have good joint matches and still need attention. Use `Shape::tips`
and `Shape::path` to inspect tied paths. Pass a `chains::PathChoice` to
`resolve_with_paths` to select one complete path.

See [the intake example](../examples/intake.rs) for a complete in-memory batch and
[the intake guide](intake.md) for decision order and compatibility checks.

## Retarget a pose

Choose structural drivers and align the rest pose once. Reuse a
`pose::Plan` for disjoint reaches or a `pose::ContactPlan` for overlapping
contacts. Use one `pose::Workspace` per animation stream. Inspect each reach
or contact report before baking. See the [pose guide](pose.md) for
transform composition, sampling and constraints.
