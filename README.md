# Unison

Unison is a private Rust library for in-memory skeleton correspondence
and pose retargeting. The **source** receives motion. The **target**
provides reference joints and animated transforms. Input row indices stay
stable even when children appear before parents.

| Task | Start with | Example |
| --- | --- | --- |
| Preview names and resolve ambiguous pairs | `Matcher` | [Independent consumers](examples/consumers.rs) |
| Inspect weighted strands and choose paths | `chains::Chains` | [Branched strands](tests/branches.rs) |
| Prepare imported groups and resolve weights | `intake::Intake` | [Intake](examples/intake.rs) |
| Align rest poses and reach with separate limbs | `pose::Plan` | [Arm motion](examples/pose.rs) |
| Hold several points on shared joints | `pose::ContactPlan` | [Simultaneous contacts](examples/contacts.rs) |

## Match two rigs

```rust
use unison::{Bone, Matcher, Outcome, Reason, Skeleton, Twists};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = Skeleton::new(vec![Bone::named("左足"), Bone::named("足D.L")])?;
    let target = Skeleton::new(vec![Bone::named("thigh.R"), Bone::named("thigh.L")])?;
    let rows = Matcher::new(&target).correspond(&source, &[], Twists::Defer)?;
    assert_eq!(rows, vec![Outcome::Matched { target: 1, reason: Reason::Alias }; 2]);
    Ok(())
}
```

Each result belongs to the source row at that index. Multiple rows can match
the same target. Literal names win over aliases for ordinary joints. Equal
candidates stay ambiguous. An unresolved row may point to a matched **source**
ancestor for review. An exclusion or ambiguity stops that lookup.

The matcher also recognizes scoped humanoid labels such as
`mixamorig:LeftForeArm`, `DEF-forearm.L` and `lowerarm_l`. Unknown
control names keep their original spelling. For reliable hierarchies,
opt into `Matcher::new(&target).with_hierarchy()` or the same builder
on `Intake`. It can narrow tied names to descendants of a previously
matched joint. Inspect `Reason::Hierarchy` and keep any remaining ties
for manual review. Disconnected imports should use the default policy.

Pass `Choice::Pair { source, target }` or `Choice::Exclude(source)` in the
second argument to resolve a row explicitly. Invalid indices, repeated choices
for one source and invalid twist radii fail the call.

Parents can follow children. Missing names and rest frames are allowed. Supply
absolute joint origins in metres with +Z up, +X toward the subject's left and
−Y forward. The optional basis multiplies column vectors and stores rows.
Convert local or inverse bind transforms before calling.

Use `Outcome::structural_target()` to separate structural matches from
automatic twist destinations before binding a pose. Keep the full
`Outcome` for preview and review. The [compatibility guide](docs/compatibility.md)
describes supported rules, gaps and provenance.

## Inspect weighted strands

Supply one weight summary per joint. The adapter marks body regions and
protected joints, including explicit exclusions. Unknown joints can have
local names. The thresholds below are synthetic fixture inputs.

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
See `tests/strands.rs` for a synthetic two-rig example.

For branched hair and skirts, every source member participates. The target
uses the longest complete path by rest length. Where equally long paths
disagree, `Review::Tie(Comparison::Path, indices)` lists the possible target
joints for that source row. Shared links remain available. See
`tests/branches.rs` and the reference comparison in `docs/compatibility.md`.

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

See `examples/intake.rs` for a complete in-memory batch and
[the intake guide](docs/blender-intake.md) for decision order and compatibility checks.

## Retarget a pose

The **source** is the rig being moved. The **target** supplies the motion.
Use structural matches from `Prepared::holders()` or explicit
`pose::Binding` rows. Call `pose::align` once for rest placement, then
compile `pose::Plan::new` against the aligned source. For each frame,
pass target model-space rest-to-now transforms to `Plan::pose_into`
with a reusable `pose::Workspace`. The output transforms start in aligned
source rest space.

Choose `ReachSpace::Relative` per limb to transfer fractional extension.
Use `pose::ContactPlan` for several simultaneous point contacts on
overlapping paths. Read `Workspace::transforms()` alongside `contacts()`
or `reaches()`. Failed calls clear outputs and reports. A successful solve
may still miss a requested position. Check each contact before baking.

See `examples/pose.rs` for a complete wrist reach including conversion of
absolute frames, and [the pose guide](docs/pose.md) for driver rules, constraints and
the Overtone comparison.

## Boundaries

| Owner | Responsibility |
| --- | --- |
| Unison | Analyze hierarchies, recognize bone roles, match joints and chains, and compute retargeting transforms. |
| Contour | Supply math primitives, geometry, skinning, weight projection, seam matching, filling and smoothing. |
| Cadenza | Fit garments and own morphs and corrections. |
| Legato | Simulate secondary motion. |
| Inlay | Own GLB storage and glTF skin accessors, including inverse bind matrices. |
| Maestro | Read Blender scenes, present matches and apply edits through Blender. |
| Overtone | Own game tables, character identity, palette decoding, formats, locks, writes and derive. |
| Borrow | Coordinate conversion of a donor mod into a target mod, including its pieces, materials and authoring choices. |

Maestro and Borrow can consume the same matching logic independently. Unison takes data in memory and has no dependency on either workflow. File decoding, game discovery and mod persistence belong to callers.

## Verify locally

Use Rust 1.95 or later with rustfmt and Clippy. The only runtime dependency
is `contour-math` at a pinned Git revision. On a new machine with access,
run `cargo fetch --locked` once. The following checks then run offline.

```sh
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --locked --offline --example contacts
```

[Release checks](docs/release.md) cover the full suite, benchmarks and
a downstream build from a local source archive. The separate
[Maestro 0.3.0 check](docs/maestro-030.md) exercises the private Git pins
and documents expected matching results for synthetic rigs. The optional
[Blender round trip](docs/blender-test.md) reopens 481 frames of synthetic
motion and verifies fractional playback, coupled contacts and skinning.
Blender and Python are test tools. The Rust library has no host dependency.

Licensed under GPL-3.0-or-later. See `LICENSE` for the full text.
