# Prepare and resolve an imported rig

Use `intake::Intake` when you have joint roles and weight summaries and
need to resolve disconnected hierarchies or unknown strands. For a
name-only preview, start with [matching](WORKFLOWS.md#preview-names-and-overrides).

## Build a reusable target

The [working example](../examples/intake.rs) uses a detached strand, a
duplicate head alias and a host vote. Keep all indices tied to the same
two rig revisions. Run it with `cargo run --locked --example intake`.

1. Supply absolute joint positions in metres, roles and weight summaries.
   Use `Role::Unknown` even for a nonblank local name if the host cannot
   classify it. The adapter supplies the same region ID for corresponding
   body attachments. Convert the host's named parents into validated indices.
   For optional symmetric alignment, `intake::centered` returns a new rig.
   It needs unique left/right pairs with measured heads. Keep the originals
   for geometry and mark folded duplicates protected before centering.
2. Build `Intake::new` once for a target revision and ruleset. It retains
   name and side lookups, body and non-body coordinate indices and structural
   groups. `target().shapes()` includes weightless and blended paths. Filter
   by kind, status and region to find the strands you need.
3. For an already prepared rig, use `resolve`. This preserves many-to-one
   correspondence. For imported rigs needing hierarchy repair, use `prepare`
   and the procedure below. Both routes return decisions in source order.
4. Inspect the returned `Resolution`. Each source row has a match,
   a review issue or an exclusion. Use the group, proposal and reach
   records to explain decisions before applying any edits.

## Optional hierarchy repair

`prepare` folds automatic duplicate canonical labels onto the shallowest
source within the same colon-delimited namespace and structural target.
Ambiguous matches, local chain labels and manual choices stay independent. Use
`representatives()` to aggregate each vertex's groups before measuring
weights. A folded row has zero mass and mirrors its representative's
decision. The source rig remains unchanged.

For matched roots, `prepare` finds the nearest target ancestor with an
eligible source holder in a different original tree. It uses the deepest
such holder and revalidates the proposed forest. Among several direct
holders of one target, it keeps the shallowest after attachment. Explicit
pairs take priority and can share a target. Equal source priorities
return `Error::TiedSources`. Supply a choice or use the unmodified view.

For unmatched roots, use the effective skeleton and `holders()` to compute
votes outside Unison. For example, take the first weighted level below
each loose root. For each vertex there, find a nearby vertex dominated
by a matched holder outside the subtree. Add the donor weight to the
holder's vote.

`with_votes` prefers the deepest common ancestor of contributors, then a
unique maximum total mass across disconnected trees. Votes refer to
source rows. Cycles, invalid holders and tied maxima fail explicitly.

Recompute shared masses after reparenting. `Prepared::evidence` asks for
measurements against the new anchors. Combine weights first because the
lesser of two totals can differ from a sum of per-group minima. Then
call `Prepared::resolve` with the resulting evidence.

## Decisions and reach

Direct name matches and choices establish the chain boundaries. Twists
and nearby heads are considered when resolving a row. A position match
requires both joints to be body joints or both to be non-body joints.
Explicitly opposite sides are ineligible. Unknown source roles skip
position matching even after strand inference. Next come
swing or cloth proposals, then the closest source ancestor with its own
answer. A tie, missing required measurement or exclusion stops fallback.

Keep the typed result when offering a match for review.

| Decision | What to inspect |
| --- | --- |
| `Decision::Match` | Read the target index, `Method` and optional distance in metres. `Method::Ancestor` identifies the source row that supplied the match. |
| `Decision::Review` | Show the candidates or missing evidence. For a chain issue, look up the group's proposal. |
| `Decision::Excluded` | Keep the row out of automatic edits. |

In the example, source rows 1 and 2 share the same representative.
Source row 3 maps to target 2 by `Method::Swing`. The reach assessment
still flags the strand as long. A match alone cannot determine whether
to keep or split the strand.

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
Unison `399c8d0` agreed on all **1,488 target and reason pairs** and all **448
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
intentional differences on asymmetric branches.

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
