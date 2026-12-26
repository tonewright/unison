# What Blender intake needs from Unison

Reviewed Maestro `1b50dbd`, Overtone `f897a6065` and Unison `0e8ae94`.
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

## Three remaining pieces, in implementation order

1. **Resolve one answer per original joint on prepared rigs.** Add an
   opt-in Rust resolver alongside `Matcher::correspond` and `Chains::suggest`.
   Derive chain boundaries from initial direct matches. For each row try
   direct match, limb twist, nearby compatible head, swing, cloth and then
   the closest source ancestor with its own answer. Compute each joint's
   own answer once and propagate inherited results in parent order.
   Preserve explicit choices, exclusions and ties. Return target or review,
   method, distance where applicable and the source of inherited evidence.
   Let the adapter translate methods into `Word`, `Chain` and `Nearest`.
   Overtone counts close twists and positional matches as `Word`. Its
   3 cm positional test skips originally unknown joints and compares body
   versus non-body only. Keep the radius caller-supplied and test wrong-side
   candidates and ties before enabling this rule.
2. **Prepare the hierarchy without losing rows.** In `donor.rs::of_rig`
   aliases collapse onto the shallowest representative. Parents and group
   references follow it. Separately, Borrow's `matching.rs::matches`
   reconnects matched roots through target ancestors and keeps one direct
   holder per target. Support that as an optional view over stable indices.
   Preserve default many-to-one matching. For loose roots accept weighted
   votes from host geometry queries and resolve a shared ancestor where
   possible. Recompute shared mass for changed anchors. Today's per-joint
   totals cannot reconstruct those votes. Keep original heads alongside
   any aligned analysis positions and original roles alongside inferred ones.
3. **Expose reach for long and unmatched strands.** Extend the existing
   anchor, region, members and weight status with path alternatives, member
   distances, run length, lowest head and downward displacement of the mean
   head. Borrow's `chains.rs::read` can infer a hanging strand's kind from
   its region when no target exists. `Taken::outrun` flags a matched run
   strictly over 1.5 times the target run or an unmatched hanging strand
   below a body landmark. Let the host supply region conventions, landmarks
   and cutoffs. Keep structural target paths available for panel analysis
   even when weight sharing disqualifies them as free strands.

## Synthetic checks

A temporary Rust harness called Overtone's original `taken`, `hers` and
`outrun` with minimal in-memory types and vector arithmetic. It compared
Unison's nearest-twist matcher and intake suggestions. Both rigs started
with neck and head at heights 1 and 1.25 m. Each added joint followed the
previous one, with unit mass and zero shared mass.

| Probe | Overtone | Unison today |
| --- | --- | --- |
| Add `neck 1` after head at 1.70 m, target has one neck | Head via ancestor, since neck already has a holder | Neck via segment fallback |
| Add a body joint named `chest` 1 cm above neck | Neck by position, counted as Word | Unresolved with head hint |
| Same point with unknown role | Head via ancestor | Unresolved with head hint |
| Two declared hair joints coincident with differently numbered target hair | Both Word by position | Two swing proposals |
| Same heads with unknown roles | Both Chain after inference | Same two swing proposals |
| Unknown strand dropping 0.50 m from head height, 0.25 m to the side, no target strand | Inferred hair, both inherit head, root flagged by outrun | NoTarget |
| Same strand against 0.25 m of target hair | Both Chain, root still flagged by outrun | Two swing links |
| Left forearm twist 1 cm then 6 cm from the only left forearm | Same limb, Word then Nearest | NearestOnLimb twice |

These are joint-level observations. The probes did not run Blender, mesh
voting, strand creation or final weight handling. First retain these cases
as resolver tests, adding threshold equality, ties, reordered parents and
excluded ancestors. Before switching a host, compare group pairs, reason
counts, kept groups, split shares and overhang vertices on synthetic inputs.
No group should be both paired and split. API 1's `waits` asks the user to
choose a source character. It cannot represent a joint tie. Keep unresolved
differences on the existing host path until the adapter can surface them.

## Separate work to remove the Borrow dependency

All seven production modules of `overtone-take-in` use Borrow. Replacing
matching alone leaves these responsibilities with their respective owners.

| Area | Work outside Unison |
| --- | --- |
| `model.rs`, `donor.rs`, `whose.rs`, `lib.rs` | Host model and group adapters, coordinate conversion, source choice, palettes, guessed names, helper filtering and format limits. Inlay handles GLB storage. |
| `weighed.rs`, `panels.rs`, `lib.rs` | Contour geometry, surface queries, weight projection, seams, influence selection and overhang processing under host policy. The API's `past` checks influence limits. |
| `strands.rs`, `panels.rs` | Host strand budgets, panel grouping policy, thinning, extra bones, group splits and metadata. Legato owns secondary motion. Maestro applies edits. |

One performance opportunity is to cache immutable target analysis per model
revision. `answered` constructs `Onto::of` before selecting a route, including
face data unused by matching. Measure repeated `whose` calls before and after
any host change. Keep source-dependent masks per request.
