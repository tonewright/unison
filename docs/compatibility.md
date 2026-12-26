# Scope and compatibility plan

Keep one Rust library. First validate a forest of rest joints without sorting its rows.
Then match prepared source and target skeletons and expose every decision by source index.
Use only synthetic rigs. No host migration, file reader, FFI layer or executable service.

## Reference at Overtone f1d095b11

| Reference | What crosses the boundary |
| --- | --- |
| borrow/skeleton, Onto | Joint names, parents and absolute rest frames. Leave meshes, face indices, neck rings and donor centring out. |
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
the only positional comparison is Euclidean distance. Leave matrix conversion,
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

## Compatibility limits

| Case | Current rule |
| --- | --- |
| Ordinary labels | Compare nonblank original names exactly, then canonical aliases on both rigs. Preserve duplicate targets at the best rule in index order. The host must remove local group or palette identifiers before matching. |
| Body aliases | Match sided tool names and full-width digits. Keep canonical finger numbering distinct from the tool's zero-based thumb. No side inference from position. |
| Numbered segments | Only a missing numbered neck or spine can fall back to the unnumbered name. Overtone's general suffix removal would also match arbitrary numbered labels. |
| Statements | Use validated indices. A host can resolve name-based edits and last-write precedence beforehand. Pairing never reserves a target or removes another match. |
| Twists | Defer by default. Limb uses the same side by name. Nearest requires aligned absolute heads. All canonical namesakes inside the caller's inclusive radius tie for priority. Otherwise compare the limb and its twists and retain every exact distance tie. Missing required positions or overflow leave a gap. |
| Chains | Face, hair, skirt and cloth labels have local numbering. Explicit choices can map them. `unnamed_chains()` reports only blank terminal paths, stopping at a fork or named joint. Overtone's unnamed category also covers unknown labels. |
| Hierarchy | A matched ancestor is a hint. There is no automatic inheritance, root attachment, deepest-holder search or weighted vote. |

The host retains character selection and the same-skeleton decision. Unison does
not yet centre rigs, infer a general match from proximity or compute retargeting transforms.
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
angle around the anchor. It compares distances down each simple path as
fractions of path length. Target fractions are searched by binary search.
Intake additionally requires an unknown group's lowest joint to descend
more than the selected fraction of its straight-line displacement. At equal
lowest heights even the shallowest slope must pass. The nearest eligible
target joint to the group's mean head must be closer than the supporting
body joint. Its kind determines how to proceed. Cloth compares each head
separately against all eligible cloth in the same region using that same
strict distance test.

Ties across kinds, angles, fractions and cloth joints are reported for review.
So are missing positions, undefined angles, zero-length multi-joint paths
and branched swing paths. The current implementation does not invent a
strand kind from a region with no target. It omits automatic root attachment,
motion references, authoring new bones, simulation and transfer of weights.

**Next step** — Test asymmetric weighted forks with unequal path lengths
and equal longest paths before extending swing mapping beyond simple paths.
Keep equal alternatives visible.

## Reference checks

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

`src/names.rs` adapts the tool alias rows, side parsing and digit handling from
`runtime/overtone/src/core/overtone-borrow/src/humanoid.rs` at Overtone
`f1d095b11ed8a88c19be3dff1d439fbb1ad43eb5`, copyright 2026 stringwright,
GPL-3.0-or-later. The host vocabulary check is replaced with local canonical
spelling protection. Chain and twist handling follows the conventions in
`overtone-bone-names/src/lib.rs`. The [license text](../LICENSE) comes from
the same revision. The crate is private and Cargo publication is disabled.
