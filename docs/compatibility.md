# Matching rules and compatibility

Unison accepts validated joint forests, evidence and evaluated motion in
memory. The library preserves original source indices throughout matching,
intake and posing. Hosts own transport, storage, scene evaluation and edits.
The [release checks](release.md) exercise this boundary on synthetic rigs.

## Reference at Overtone f1d095b11

| Reference | What crosses the boundary |
| --- | --- |
| borrow/skeleton, Onto | Joint names, parents and absolute rest frames. Optional symmetric analysis heads. Leave meshes, face indices and neck rings out. |
| borrow/humanoid, matching, stated | Preserve sided tool aliases and the distinction between ordinary names and locally numbered twists or chains. Resolve author statements into index choices before the call. |
| borrow/paired | Borrow changes parents, chooses a holder per target and computes swings. Intake additionally reads unnamed strands on a copy, lays cloth and resolves fallbacks in hers. Keep a reusable correspondence separate from both policies. |
| take-in/donor, whose, strands | Preserve source rows even where intake folds aliases. Hosts choose the source, handle group provenance, palette ambiguity and manual picks, and decide what to do with long strands. |
| rig, rebone, formats | Rig reconstruction, reference tables, slot recovery and one-to-one assignment solve different problems. A correspondence can have several sources for one target. |

Check validation errors, stable order, both sides of aliases, duplicate targets, manual
choices, twist evidence, chains and ties. Compare against source rules before any
migration. Synthetic tests alone cannot establish full parity with either workflow.

## Consumer contract

Maestro's native session can build a `Skeleton` per rig revision from its existing
typed buffers. Keep row order, resolve parents to row indices and convert each
absolute affine frame into a head and optional basis. The layout follows
Contour's f64 vector and row matrix conventions. Arrays suffice here because
the spatial tests use distances, offsets and angles. Leave matrix conversion,
inversion and skinning with the caller and Contour. Validation checks finiteness,
parent bounds and cycles. It accepts singular bases, multiple roots and empty rigs.

Borrow the target with `Matcher::new(&target)` once per batch. Call
`correspond(&source, &choices, twists)` for a preview and again after a choice.
Keep the resulting rows and choices associated with the same two rig revisions.
Discard stale indices on a rig edit. The editor can display candidate indices,
reasons and gaps before applying any edits. This requires no new Python operation,
per-mesh executable or transport.

Borrow can call the same Rust API independently. Group the matched source rows
by target before selecting motion drivers. The example deliberately leaves
ambiguous, deferred and excluded rows out of those groups.

## Direct matcher limits

| Case | Current rule |
| --- | --- |
| Ordinary labels | Compare nonblank original names exactly, then canonical aliases on both rigs. Preserve duplicate targets at the best rule in index order. The host must remove local group or palette identifiers before matching. |
| Body aliases | Match sided tool names and full-width digits. Keep canonical finger numbering distinct from the tool's zero-based thumb. No side inference from position. |
| Numbered segments | Only a missing numbered neck or spine can fall back to the unnumbered name. Overtone's general suffix removal would also match arbitrary numbered labels. |
| Statements | Use validated indices. A host can resolve name-based edits and last-write precedence beforehand. Pairing never reserves a target or removes another match. |
| Twists | Defer by default. Limb uses the same side by name. Nearest requires aligned absolute heads. All canonical namesakes inside the caller's inclusive radius tie for priority. Otherwise compare the limb and its twists and retain every exact distance tie. Missing required positions or overflow leave a gap. |
| Chains | Face, hair, skirt and cloth labels have local numbering. Explicit choices can map them. `unnamed_chains()` reports only blank terminal paths, stopping at a fork or named joint. Overtone's unnamed category also covers unknown labels. |
| Hierarchy | A matched ancestor is a hint by default. With `with_hierarchy()`, a literal or alias tie can narrow to strict descendants of the nearest structural match. Exclusion or ambiguity cuts the search. No compatible branch leaves the original tie intact. |

Unison also recognizes common humanoid import spellings on either rig.
Examples include `mixamorig:LeftUpLeg`, `DEF-shin.R`, `left_lower_arm`
and `upperarm_l`. The `mixamorig` namespace distinguishes `LeftLeg`
(calf) from the older tool spelling `leg.L` (thigh). A bare `LeftLeg`
does not force either interpretation. Unknown controllers and Blender
number suffixes such as `.001` retain their literal labels. These rules
cover the synthetic fixtures in `tests/correspondence.rs`. They do not
establish compatibility with every exporter or authoring convention.

The host retains character selection and the same-skeleton decision. The
separate intake API provides centering, proximity, inheritance and
attachment. The [pose guide](pose.md) covers retargeting transforms.
The host supplies all thresholds. See Overtone's TAKEN-IN, TOOL-SKELETONS,
STATED-GROUPS, HAND-RENAMES, ONE-SKELETON, LAID-CLOTH and OWN-STRANDS decisions.

## Weighted recognition

The optional `chains` module takes aggregate evidence. For each joint sum
its weights over vertices. For shared mass sum the lesser of its weight
and its nearest body ancestor's weight at each vertex. Supply zero shared
mass on anchors, protected rows and unanchored joints. Keep the same set of
vertices and units across both calculations. A missing measurement must not
be presented as a measured zero. Leave this pass out until evidence is ready.

Supply the same region ID for corresponding attachment regions across
both rigs. Separate sides when relevant. Mark supporting body joints as
`Body(region)`. Use `Protected` for other reserved rows, including exclusions,
ambiguous matches and explicit non-body pairs. A protected row breaks
attachment. This API never merges its proposals into `Matcher` output.

Analysis visits each joint a bounded number of times, even on a deep fork.
It rejects subtrees containing body or protected rows, splits low-mass
unknown branching roots and compares the group's summed shared mass with
its total mass. A low ratio qualifies a group for further checks. A high
ratio indicates a body helper. This does not compute helper motion.

Declared mode matches free hair and skirts by region, kind and circular
angle around the anchor. It compares distances along the hierarchy as
fractions of the longest root-to-tip length in each group.
Intake additionally requires an unknown group's lowest joint to descend
more than the selected fraction of its straight-line displacement. At equal
lowest heights even the shallowest slope must pass. The nearest eligible
target joint to the group's mean head must be closer than the supporting
body joint. Its kind determines how to proceed. Cloth compares each head
separately against all eligible cloth in the same region using that same
strict distance test.

Ties across kinds, angles, paths, fractions and cloth joints are reported
for review. So are missing positions, undefined angles and zero-length
multi-joint groups. `Reach::assess` can apply a caller's regional fallback to
a descending unknown group with no target. Motion references, authoring
new bones, simulation and transfer of weights are outside this pass.

## Asymmetric forks

Sum three-dimensional edge lengths along actual parent links, starting at
the strand root. A source branch ending halfway down the longest branch
reaches only halfway down the target. Project each source distance once
onto the target scale. This preserves the midpoint of target distances
1 and 2 on a path of length 3, which rounding each fraction separately lost.
A singleton contributes only the root at distance zero.

Use the longest complete target paths. When several tie, find the nearest
joint on **each** path, then take their union. An exact sample on one path
cannot disqualify another equally long path. A single winner resolves the
row. Several winners on a common segment give `Comparison::Fraction`.
Disagreement across paths gives `Comparison::Path`. The latter is a new
enum variant for consumers with exhaustive matches. Both report sorted
target joint indices. The old `Review::Branch` remains reserved.
These are per-joint alternatives. A caller selecting a coherent motion
driver must still resolve the path as a whole. Length ties use equality
of computed f64 values. Nearly equal measured lengths can still differ.

The implementation counts deepest leaves in a reverse traversal. A shared
trunk is stored once. On tied paths each joint covers an interval of
source positions where it wins on at least one path. The interval ends at
the midpoint toward the farthest eligible next distinct joint. Coincident
joints share boundaries. Sorted queries let the matcher walk common
intervals once and binary search the remaining branches. Very broad ties
can still require many output indices.

Use `Chains::suggest_with_paths` or `Intake::resolve_with_paths` to choose
a target root and longest tip per eligible source group. A stale selection
returns `ChainError::Path`, a new variant for exhaustive matches.
See the [intake guide](blender-intake.md) for final decisions and checks.
`pose::follow` derives and validates bend references from accepted swings.

## Reference checks

### Branched hair

A temporary Rust harness called `paired()` and `taken()` from Overtone
`f1d095b11` with its original chain, matching, skeleton and name code plus
minimal in-memory support types and vector arithmetic. The
[retained grid](../tests/branches.rs) varies the first two edge lengths
independently from 1 to 3 eighths of a metre and both total lengths from
4 to 6 eighths. It uses straight and forked sources, declared hair in
both modes and unknown hair in intake. Each row below covers 162 cases.

| Target selected by Overtone | Same unique link | Unison tie includes reference | Reference absent |
| --- | ---: | ---: | ---: |
| Unique longest path | 1,014 | 120 | 0 |
| One of several longest paths | 246 | 888 | 0 |
| Shorter path | 240 | 12 | 882 |

Overtone's `chains::swinging` computes depths across the whole group, then
walks to the immediate child with greatest depth at each fork. Equal steps
keep the first child. A branch starting at 5/8 m and ending there can win
over one starting at 2/8 m and continuing to 8/8 m. Unison follows the
second branch in this case. All 882 differing links came from shorter
reference paths. The comparison covers swing target indices only.

A separate test enumerates every root-to-leaf path in 1,920 nondegenerate
five-joint trees with parents preceding children and edge lengths of zero,
one or two eighths. Integer distances provide an independent check of
17,280 candidate sets. Other fixtures cover reordered indices, nested ties,
direction reversals, three-dimensional bends and zero-length edges.

### Weighted strands without target branching

A temporary Rust harness called the original `paired()` and `taken()` from
the pinned revision with its matching, skeleton, bone-name and chain code.
It supplied minimal in-memory types and vector arithmetic. Root attachment
by mesh proximity and leg reconstruction were outside these fixtures.
All **120 comparisons** agreed on the swing and cloth target indices,
including absent links. The [retained synthetic grid](../tests/strands.rs)
covers a weightless fork with a helper and a second strand, hair, skirt
and cloth, declared and unknown roles, five sharing ratios, both target
orders and both modes. The comparison excludes motion references, final
`hers()` fallbacks and full host execution. Overtone may infer a type even
on a helper that it later rejects. Unison filters by weight first.

A one-off Rust comparison used Overtone's `humanoid::word`, bone-name helpers,
`matching::counterpart` and `matching::along_limb` at the revision below.
The harness supplied a simple name lookup and Euclidean vector operations.
It compared target indices on synthetic inputs. It did not run either host.

| Inputs | Agreement |
| --- | --- |
| Every listed tool spelling, both sides where applicable, with a single canonical target and twists mapped to limbs | 164 of 164 |
| Two numbered segments, an exact head, local hair and cloth labels, a deferred twist and a wrong-side thigh | 7 of 7 |
| A forearm twist at 89 non-tied positions on each side under four target rotations | 712 of 712 |

[The sweep test](../tests/twist_sweep.rs) retains the geometry and also checks
the 16 midpoint cases. Unison reports both candidates at those midpoints.
The reference picks the first minimum. The comparison radius is a test input.

## Branch measurement

The [fork benchmark](../benches/branches.rs) measures `suggest` on prepared
analyses with a shared trunk and one source tip. One target tip is longer
than the rest, or all tips tie. On the same Windows machine with Rust 1.95,
three runs per build gave these ranges of seven-batch medians. The
baseline is the first working branch implementation, not Overtone.

| Trunk joints | Tips | Longest paths | 8d6639c | 99531e6 |
| ---: | ---: | --- | ---: | ---: |
| 4,096 | 1,024 | One | 696–726 µs | 347–388 µs |
| 4,096 | 1,024 | All | 1.28–1.34 ms | 0.55–0.58 ms |
| 32,768 | 8,192 | One | 8.42–8.58 ms | 4.57–5.45 ms |
| 32,768 | 8,192 | All | 15.24–17.53 ms | 6.33–7.23 ms |

The optimized version walks dense ordered queries once and allocates
candidate lists only for ties. Timings exclude rig construction, weight
analysis and host work. Repeated inputs with many tied source tips can
produce much larger outputs than this fixture.

## Direct preview measurement

The [preview benchmark](../benches/preview.rs) has 184 literal joint hits,
70 local hair labels, one twist and one tool alias. The target index skips
local chain labels. A unique canonical hit whose original label matches
literally bypasses alias parsing and candidate allocation for ordinary joints.
Duplicate targets and twists still go through their full decision rules.

On one Windows machine, Rust 1.95 with optimization, the same benchmark was
compiled against `390a904` and the optimized matcher. Three runs per version
in alternating order gave these ranges of batch medians in microseconds per call.

| Work | Before | After |
| --- | ---: | ---: |
| Build both synthetic rigs, index and match | 213–260 | 129–134 |
| Reuse both rigs and the index | 68–159 | 11.6–12.1 |

Each run used seven batches, 500 calls per batch with construction and
2,000 calls per batch with reuse. Results are workload-specific. This
does not measure weighted comparison, a host workflow or build time.

## Provenance

The intake resolver, hierarchy preparation and reach rules adapt
`overtone-take-in/src/donor.rs` and `overtone-borrow/src/{paired,matching,skeleton,chains}.rs`
under `runtime/overtone/src/core` at the same Overtone revision below.
Copyright 2026 stringwright, GPL-3.0-or-later. The implementation uses
stable indices, host-supplied votes and explicit reviews for ties.

`src/names.rs` adapts the tool alias rows, side parsing and digit handling from
`runtime/overtone/src/core/overtone-borrow/src/humanoid.rs` at Overtone
`f1d095b11ed8a88c19be3dff1d439fbb1ad43eb5`, copyright 2026 stringwright,
GPL-3.0-or-later. The host vocabulary check is replaced with local canonical
spelling protection. Chain and twist handling follows the conventions in
`overtone-bone-names/src/lib.rs`. The [license text](../LICENSE) comes from
the same revision. The crate is private and Cargo publication is disabled.
