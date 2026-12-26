# Blender intake with Unison

Original audit of Maestro `1b50dbd`, Overtone `f897a6065` and Unison `0e8ae94`.
The relevant Overtone take-in, Borrow, bone name and Blender session sources
are unchanged from `f1d095b11`. This is a compatibility plan for native API 1.

## Follow a group through Take In

Maestro's `blender/take_in.py` batches meshes by source and handles groups
already on the character. For a foreign rig it passes names, parents by
name, world heads, groups, sparse weights and mesh data through the existing
session's `whose` call. Of the weight operations in `blender/authoring.py`,
only `whose` needs cross-rig correspondence.

In Overtone's `runtime/overtone/src/core`, follow
`overtone-take-in/src/lib.rs` from `answered` to `paired_with`. An explicit
character pick takes precedence. Otherwise intake tries the supplied rig,
then numbered group recovery or a names-only fallback. The rig route calls
`overtone-borrow/src/paired.rs` functions `taken` and `hers`, then considers
which strands to keep and which vertices extend beyond the target.
It uses the swing's target index. The bend reference and full Borrow posing
pipeline can wait.

**The reason changes how weights are handled.** In `beyond`, a `Word`
match keeps its weight on that target. Other matches go through overhang
analysis unless the group rides on a kept strand's attachment. A missing
pair can also leave a group out of the weights Maestro passes to `under`.
Comparing target indices alone misses these differences.

## Rust integration

The [working example](../examples/intake.rs) uses a detached strand, a
duplicate head alias and a host vote. Keep all indices tied to the same
two rig revisions. Only the Rust caller needs to know this API.

1. Supply absolute metre-space heads, original roles and weight summaries.
   Use `Role::Unknown` even for a nonblank local name if the host cannot
   classify it. The adapter supplies the same region ID for corresponding
   body attachments. Convert the host's named parents into validated indices.
   For optional symmetric alignment, `intake::centered` returns a new rig.
   It needs unique left/right pairs with measured heads. Keep the originals
   for geometry and mark folded duplicates protected before centering.
2. Build `Intake::new` once for a target revision and ruleset. It retains
   name and side lookups, body and non-body coordinate indices and structural
   groups. `target().shapes()` includes weightless and blended paths. Filter
   by kind, status and region to suit the panel or free-strand query.
3. For an already prepared rig, use `resolve`. This preserves many-to-one
   correspondence. For imported rigs needing hierarchy repair, use `prepare`
   and the procedure below. Both routes return decisions in source order.
4. Inspect `Resolution::rows`, `groups`, `proposals` and `reach`. Propagate
   review cases to the adapter. Keep the current host route for unresolved
   cases until it supports joint review. API 1's `waits` asks the user to
   choose a character and cannot represent a joint tie.

### Optional hierarchy repair

`prepare` folds automatic duplicate canonical labels onto the shallowest
source within the same colon-delimited namespace and structural target.
Ambiguous matches, local chain labels and manual choices stay independent. Use
`representatives()` to aggregate each vertex's groups before measuring
weights. A folded row has zero mass and mirrors its representative's
decision. The source rig remains unchanged.

For matched roots, find the nearest target ancestor with an eligible
source holder in a different original tree and use the deepest such
holder. Revalidate the whole proposed forest. Among several direct
holders of one target, keep the shallowest after attachment. Explicit
pairs take priority and can share a target. Equal source priorities
return `Error::TiedSources`. Supply a choice or use the unmodified view.

For unmatched roots, use the effective skeleton and `holders()` to compute
votes outside Unison. Overtone measures the first weighted level below
each loose root, finds the nearest vertex dominated by a matched holder
outside that subtree and adds the donor weight to that holder's vote.
`with_votes` prefers the deepest common ancestor of contributors, then a
unique maximum total mass across disconnected trees. Votes refer to
source rows. Cycles, invalid holders and tied maxima fail explicitly.

Recompute shared masses after reparenting. `Prepared::evidence` asks for
measurements against the new anchors. Combine weights first because the
lesser of two totals can differ from a sum of per-group minima. Then
call `Prepared::resolve` with the resulting evidence.

### Decisions and reach

Direct name matches and choices establish the chain boundaries. Twists
and nearby heads are considered when resolving a row. A compatible nearby
head must be in the same body versus non-body class. An explicitly
opposite side is ineligible, a deliberate restriction beyond Overtone.
Unknown source roles skip position even after strand inference. Next come
swing or cloth proposals, then the closest source ancestor with its own
answer. A tie, missing required measurement or exclusion stops fallback.

| Winning method | Suggested API 1 category |
| --- | --- |
| Ordinary direct match, position, twist within the inclusive radius | Word |
| More distant limb twist or inherited match | Nearest |
| Swing, selected path or cloth | Chain |

For a fork, select an eligible target root and one of its longest tips
with `resolve_with_paths`. The choice overrides automatic angle and
position rules on that group. Joint choices and exclusions are applied
first. A masked or incompatible selection fails. Midpoints can still
tie on a single path. `Issue::Chain(root)` points back to the proposal
containing the detailed group or joint review.

Call `Reach::assess` with settings for each record's region. A matched
strand is long only when its run strictly exceeds the allowed multiple
of the target run. For an unmatched hanging strand, compare its lowest
head with a body landmark such as the neck or mid-thigh. A descending
unknown group without a target can use a caller-supplied regional kind.
This fallback changes the assessment only. A missing landmark, rejected
shape or target tie remains distinguishable. Hosts decide what to keep.

## Synthetic checks

A temporary Rust harness called Overtone's original `taken`, `hers` and
`outrun` at `5f98154e4` using minimal in-memory types and vector arithmetic.
The compared modules were unchanged from the audited revision. Unison
`399c8d0` agreed on all **1,488 target and reason pairs** and all **448
sets of roots flagged by outrun**. The [retained grid](../tests/intake.rs)
checks the same expectations offline. Both rigs start with neck and head
at 1 and 1.25 m, with unit mass and zero shared mass.

| Cases | What varied |
| ---: | --- |
| 144 | Declared and unknown two-joint strands, eight source and eight target runs in eighths of a metre, plus absent target strands |
| 303 | Forearm twist, body and unknown joints at 101 offsets each, from −50 to 50 steps of 1/256 m |
| 1 | A second neck competing for the original neck's structural slot |

The synthetic reference radius was 3 cm. The run multiplier was 1.5.
Coincident declared hair resolved by position, while unknown hair at the
same heads resolved by swing. A 0.50 m unknown strand over 0.25 m of
target hair had two swing links and still exceeded reach.

These checks exclude mesh voting, final weight processing, creation of
bones and Blender execution. Other tests exercise votes, ties, thresholds
and reordered parents. See the [fork comparison](compatibility.md) for
intentional differences on asymmetric branches. Before any host switch,
compare group pairs, reason counts, kept groups, split shares and overhang
vertices on synthetic inputs. No group should be both paired and split.

## Positional lookup measurement

The [intake benchmark](../benches/intake.rs) gives every source a unique
position hit and no name hit. A single Windows run compared seven-batch
medians for 1,024 joints with target indices reused. On a horizontal line
the original height-only scan took 41.37 ms. Choosing the narrowest of
three per-axis ranges and caching sides took 0.65 ms. On a vertical line
the same builds took 1.24 ms and 0.62 ms. A separate grid checks 1,372
queries against a full 3D scan. Dense coincident points can still require
a full scan and large tie lists. These timings exclude index construction
and host work.

## Separate work to remove the Borrow dependency

All seven production modules of `overtone-take-in` use Borrow. Replacing
matching alone leaves these responsibilities with their respective owners.

| Area | Work outside Unison |
| --- | --- |
| `model.rs`, `donor.rs`, `whose.rs`, `lib.rs` | Host model and group adapters, coordinate conversion, source choice, palettes, guessed names, helper filtering and format limits. Inlay handles GLB storage. |
| `weighed.rs`, `panels.rs`, `lib.rs` | Contour geometry, surface queries, weight projection, seams, influence selection and overhang processing under host policy. The API's `past` checks influence limits. |
| `strands.rs`, `panels.rs` | Host strand budgets, panel grouping policy, thinning, extra bones, group splits and metadata. Legato owns secondary motion. Maestro applies edits. |

The host can cache immutable target analysis per model revision. `answered` constructs `Onto::of` before selecting a route, including
face data unused by matching. Measure repeated `whose` calls before and after
any host change. Keep source-dependent masks per request.
