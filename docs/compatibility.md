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
not yet centre rigs, infer a match from general proximity, read weighted-mesh
evidence, choose chain swings, lay cloth or compute retargeting transforms.
The host supplies all thresholds. See Overtone's TAKEN-IN, TOOL-SKELETONS,
STATED-GROUPS, HAND-RENAMES, ONE-SKELETON, LAID-CLOTH and OWN-STRANDS decisions.

**Next step** — Compare synthetic paired and taken cases for an unnamed fork
with a weightless parent, a weighted helper and two possible target strands.
Add optional per-joint mass and shared-weight evidence only once the fixtures
distinguish a free strand from a helper. Keep simulation and strand authoring
in their respective consumers.

## Reference checks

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

## Provenance

`src/names.rs` adapts the tool alias rows, side parsing and digit handling from
`runtime/overtone/src/core/overtone-borrow/src/humanoid.rs` at Overtone
`f1d095b11ed8a88c19be3dff1d439fbb1ad43eb5`, copyright 2026 stringwright,
GPL-3.0-or-later. The host vocabulary check is replaced with local canonical
spelling protection. Chain and twist handling follows the conventions in
`overtone-bone-names/src/lib.rs`. The [license text](../LICENSE) comes from
the same revision. The crate is private and Cargo publication is disabled.
