# Unison

Unison is a standalone Rust library for matching rest skeletons in memory.
It preserves bone indices and reports the evidence behind each decision.
It can also distinguish free strands from body helpers and propose
chain links. The optional intake resolver combines these decisions and
measures how far strands extend. The pose module aligns rest rigs and
retargets animation frames through a reusable plan.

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

See `examples/consumers.rs` for independent Maestro and Borrow calls and
`docs/compatibility.md` for the supported rules, gaps and source history.

## Inspect weighted strands

Supply one weight summary per joint. The adapter marks body regions and
protected joints, including explicit exclusions. Unknown joints can have
local names. The thresholds below are synthetic fixture inputs.

```rust
use unison::{Bone, Skeleton, chains::{Chains, Evidence, Limits, Role, Status}};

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
# Ok::<(), Box<dyn std::error::Error>>(())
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
`docs/blender-intake.md` for decision order and compatibility checks.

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
overlapping paths. Inspect `Workspace::contacts()` for any residuals.

See `examples/pose.rs` for a complete wrist reach including conversion of
absolute frames, and `docs/pose.md` for driver rules, constraints and
the Overtone comparison.

## Boundaries

| Owner | Responsibility |
| --- | --- |
| Unison | Analyze hierarchies, recognize bone roles, match joints and chains, and compute retargeting transforms. |
| Contour | Compute geometry, project and transfer surface weights, and select and normalize influences. |
| Inlay | Read and write glTF nodes, skins, accessors and inverse bind matrices. |
| Maestro | Read Blender scenes, present matches and apply edits through Blender. |
| Overtone | Resolve game-specific reference data, palettes and limits, and own mod locks and writes. |
| Borrow | Coordinate conversion of a donor mod into a target mod, including its pieces, materials and authoring choices. |

Maestro and Borrow can consume the same matching logic independently. Unison takes data in memory and has no dependency on either workflow. File decoding, game discovery and mod persistence belong to callers.

## Verify locally

Unison uses the pinned `contour-math` crate for affine composition,
rotation fitting, quaternion interpolation and swing/roll decomposition.
The offline commands assume that revision is already in Cargo's cache.
On a new machine with repository access, run `cargo fetch --locked` first.
All tests and examples use synthetic data.

```sh
cargo build --locked --offline
cargo test --locked --offline
cargo run --locked --offline --example consumers
cargo run --locked --offline --example intake
cargo run --locked --offline --example pose
cargo clippy --locked --offline --all-targets -- -D warnings
cargo fmt --check
cargo bench --locked --offline --bench preview
cargo bench --locked --offline --bench branches
cargo bench --locked --offline --bench intake
cargo bench --locked --offline --bench pose
cargo bench --locked --offline --bench animation
```

The [optional Blender round trip](docs/blender-test.md) needs a local
Blender executable. It reopens 481 frames of synthetic animation and
checks fractional playback, six scale inheritance modes, asymmetric
constraints and a fork with two IK chains sharing one joint. It compares
linear and Preserve Volume skinning on four-segment B-Bones and vertices
with up to four bone influences under moving, scaled and mirrored parents.

The benchmarks measure direct matching, weighted forks, positional
intake and pose evaluation on synthetic rigs. None makes timing assertions.

Licensed under GPL-3.0-or-later. See `LICENSE` for the full text.
