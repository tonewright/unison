# Retargeting a skeleton

[Run the arm example](../examples/pose.rs) with `cargo run --example pose`.
The source is the skeleton receiving motion. The animated target supplies
the motion. Both use absolute model coordinates, metres, +Z up, +X left,
−Y forward, row matrices and column vectors.

## Once per rig revision

1. Choose structural correspondences. `Intake::prepare` provides a hierarchy
   and `holders()`. If using it, take the skeleton from that same prepared
   view. Remap folded aliases through `representatives()` before applying
   weights or reading transforms. Preserve unresolved choices in the host.
   An intake match inherited from a parent is a poor independent pivot.
2. Build one `Binding` per source row explicitly or use `pose::bindings`.
   Pass original roles and a callback for the mass shared between an
   unmatched body helper and each adjacent matched joint. The helper takes
   the lower share of their sum. Zero evidence on both sides leaves a rider.
   Missing measurements and equally close lower matches need review.
   A named twist uses its position along the limb once evidence establishes
   that it is a helper. Consecutive twists divide the remaining roll.
3. If both rigs already share a rest pose, skip alignment. Otherwise call
   `pose::align` on the bindings. Keep the original rig and the returned
   transforms together. Choose a fit from the table below.
4. For strands, analyze the aligned rig with `Chains::analyze` and use
   `Mode::Declared` to reproduce the Borrow route. Pass accepted proposals,
   target longitudinal axes and the original drivers to `pose::follow`.
   The root measures bend against its target's parent. Every later link
   measures against its own source parent's mapped target. This retains
   intervening bends on sparsely sampled chains. The axis removes axial
   roll. Tied joint links, duplicate assignments and invalid references
   fail the call. Select a path explicitly when branches disagree.
5. Compile `Plan::new`. To preserve endpoint positions, supply selected
   `Limb` triples. `pose::limbs` finds canonical arm and leg triples,
   skipping intervening helpers. An empty list disables reach. For
   weighted orientation guides use `Plan::with_guides`.

| Fit | Behavior |
| --- | --- |
| `Preserve` | Rotate about carried pivots and preserve source lengths. A single direction retains parent roll. A unique bilateral pair aligns across the body. Several directions use Contour's proper rotation fit. Spine rows act together and short clavicle and neck rows follow their carrier. |
| `Height` | First fit one uniform scale to shoulder and hip heights above the lowest matched point. If those landmarks are absent, use matches above the lowest quarter of the source span. Flat or uninformative heights keep unit scale. |
| `Target` | After height and rotation alignment, adjust humanoid limb lengths along their own axes. Widths keep the uniform scale. The torso reaches between hips and neck, hands follow the forearm turn toward a knuckle, feet keep the lower leg turn, and accessories ride rigidly. |

Alignment needs every source head and the matched target heads. A basis,
when supplied, receives the same linear transform as the head. No
orthogonality is assumed for this **rest** data. The torso uses joint
landmarks alone. Face seating, head sizing, shoe shaping and custom rest
corrections belong to the consumer.

## Each animation frame

For each target row, pass `Some(delta)` or `None` if its motion is absent.
A delta maps absolute rest points into the current model space. Given
absolute joint frames, compute `posed.then_after(&rest.inverse()?)`.
Singular rest frames cannot be inverted. Local transforms must be composed
up their hierarchy before this step. Convert both rigs to the same axes
and units. Referenced input deltas must be finite proper rotations with
positive uniform scale and finite translation. Shear, reflections and
anisotropic animation scales are unsupported. For borderline floating-point
errors, Unison estimates uniform scale from the mean length of all three
columns. It screens their normalized lengths and pairwise dot products.
Borderline cases must be within `1e-5` per column of the nearest proper
rotation in Euclidean norm. This keeps the acceptance decision independent
of which axis carries the largest rounding error. A missing driver follows
the parent transform, or identity at a root.

Each matched joint turns around its own carried pivot. Structural matches
skip intervening helpers when carrying a joint. Chain links, helpers and
riders follow their actual parent. `Hang` retains heading around a fixed
down direction. A `Lean` guide combines turns measured from ordered pairs
of target heads using positive weights and progressive spherical
interpolation. Consecutive joints on a guide share the reference heading
and each uses an absolute fraction of the bend. Missing or collapsed
spans are skipped. The caller chooses the spans, weights and fractions.
This rule has no simulation, history or mesh inputs.

Use a separate `Workspace` per concurrent stream. `pose_into` reuses
storage and returns one affine per source joint. Read `work.transforms()`
alongside `work.reaches()` or `work.contacts()` after the call. A failed
frame clears both transforms and reports. Consume the slices before
reusing the workspace. Given a result `delta[i]` and an alignment `fit`,
apply `delta[i].then_after(&fit.transforms[i])` to original source rest
points. If the rest alignment was baked already, apply only `delta[i]`.

### Sampling in an animated scene

Use the host's evaluated pose after constraints at the requested time.
Keep armature object placement separate when both rigs already share
model coordinates. An object can be mirrored or sheared in world space
while its bone deltas are valid in armature space. A constraint that
introduces actual shear in a referenced delta can still cause `Error::Frame`.

A plan has no clock or keyframe history. Reuse it for fractional samples,
including when scrubbing backwards. Interpolating a baked action between
two solves can miss a bend near full extension. The [Blender test](blender-test.md)
compares playback with independent solves at times omitted from the bake.

### Two-link reach

The first pass places the source limb. The target endpoint supplies the
goal, and its middle joint supplies the preferred side of the bend. The
solver uses the current elbow or knee if the pole is collinear. It clamps
unreachable distances to the two-link range, preserves both lengths and
keeps the end joint's own turn. The second pass only visits subtrees whose
goals need correction. Overlapping reach subtrees are rejected. Inspect
`Workspace::reaches()` after success for reached, clamped, missing or
degenerate goals.

Each limb defaults to `ReachSpace::Absolute`. To carry a gesture between
different proportions, call `plan.with_reach_space(index, ReachSpace::Relative)?`
with the limb's position in the input list. The vector from the animated
target root to its endpoint is scaled by the ratio of the two posed
limb lengths, then added to the source root. The same mapping supplies
the pole. This mode needs the target root's rest head. Extreme length
ratios may still clamp at the inner reach limit. Keep absolute mode for
a hand or foot that must reach an existing point.

For chains that share a root or have nested roots, an evaluated host pose
can transfer directly between identical rigs. Use the coupled solver below
to preserve point contacts when proportions change.

By default the first pass must already satisfy both positions exactly to
skip a correction. For single-precision input, try
`plan.with_reach_tolerance(1e-5)?`. The middle and end must both be within
this fraction of the fully extended, posed limb length of their respective
targets. This suppresses noise near extension while still allowing a pole
change to reverse the bend. The status reports whether the requested
distance was in range, even if the first pose was kept.

## Comparison and differences

The algorithms adapt Overtone `12ae671bfbea9e2492832c0b17938245b6b79f5c`,
copyright 2026 stringwright, GPL-3.0-or-later. Under
`runtime/overtone/src/core` the references are `overtone-borrow/src/rest.rs`,
the skeletal transform pass in `onto.rs`, `borrow_onto` in `lib.rs`,
the helper and strand rules in `chains.rs`, and the CPU pose evaluator
in `overtone-drive/src/drive.rs`. The decisions are BORROW, BORROW-MOTION
and CLOSED-DRIVERS. The motion-file and playback work in DANCE-MOTION is
a design, outside this port. The game-specific pose programs, palette
slots, face following, format and GPU code stay in Overtone. Legato owns
secondary motion. Contour owns skinning and geometry.

A temporary Rust harness ran Overtone's original drive and rest functions
and its skeletal axial pass with minimal support types, synthetic rigs and
its pinned Legato math `e4181b9`. Unison used Contour math `5c10608`.
The maximum absolute difference across 18,887 compared affine transforms
was below 4e-15 per component. The [retained tests](../tests/pose.rs)
check the underlying invariants independently.

| Synthetic comparison | Cases | Transforms per case |
| --- | ---: | ---: |
| Nine joints including two twists, a helper, a chain, a hanging row and a rider, 101 rotations and all 16 availability masks | 1,616 | 9 |
| Reachable nondegenerate limb goals | 101 | 3 |
| Eight-joint torso and arm with varying elbow and wrist offsets, both height and axial fits | 101 | 16 |
| Weighted guides with two target spans and all eight availability masks | 808 | 3 |

This comparison covers selected cases. Unison keeps all matched frontier
branches across unmatched rows. Overtone may take the first of several
descendants of an unmatched child. Unison rejects ambiguous helper choices,
uses exact reachable limits to avoid bending a straight limb and leaves
the first pose intact if any reach driver is missing. Ambiguous landmarks
require a caller decision. The original comparison ran without Blender,
games or real assets. The separate [Blender test](blender-test.md) checks
the full pose and skin evaluation on synthetic armatures.

## Cost

The plan stores a parent-first order and a separate list per reach subtree.
Reverse traversals replace recursive descendant searches. At frame time
only referenced targets are decoded. Workspace capacity is retained across
calls. Very large target indices still require target-sized scratch storage.

On one Windows machine using Rust 1.95, [the pose benchmark](../benches/pose.rs)
measured seven batches of 100 warm frames. For 32 matches on a 2,048-joint
target, reading all transforms took 127 µs per frame. Reading the referenced
ones took 2.7 µs. Plan construction increased from about 1.1 to 1.9 µs in
that case. For 256 matches on 256 targets both versions took about 22 µs
per frame. These timings exclude alignment, I/O, host work and skinning.

On the same 128-joint synthetic input with four disjoint reaches, splitting
the second pass by limb and skipping satisfied goals reduced the median
warm frame from 7.6 to 4.0 µs for zero corrections, 7.7 to 4.9 µs for
one, and 7.7 to 7.4 µs for four. These are local results from seven batches
of 1,000 frames per case, with identity input rotations.

## Simultaneous contacts

The [contacts example](../examples/contacts.rs) holds two hands and
releases one. Run `cargo run --example contacts` to try it.

Compile a forward kinematics plan with an empty reach list. Pass it to
`ContactPlan::new(plan, root, &ends, tolerance, iterations)`. The root
and endpoints are matched source joints. Each path follows the structural
matches back to the root, skipping helpers. The root position stays fixed.
A shared pivot receives one rotation across all active paths.

Call `pose_into(now, &goals, &mut work)` with one optional point per
endpoint, in aligned model metres. A host can hold a foot at a stored
plant position or follow a moving handle. Pass `None` to release one.
Active paths require their driver transforms. After success, inspect
`work.contacts()` in caller order for residuals and reached flags.
`work.contact_iterations()` counts accepted updates.

Both plan types provide `pivots()`, `pose()` and `pose_into()`. The
one-shot `pose()` returns owned transforms and discards all reports.
Use the workspace method for verification or animation.

The solver minimizes the sum of squared endpoint errors with equal
weights. It uses damped least squares, matrix-free conjugate gradients
and backtracking on the combined error. Rotations preserve segment
lengths. Leaf endpoints retain their animated turns. An endpoint that
is also a pivot may rotate to satisfy a downstream contact.

No time history, joint limits, ground detection, root translation or
orientation constraints are implied. Incompatible goals and singular
poses can leave residuals. A miss does not prove a goal is impossible.
For instance a perfectly straight chain asked to shorten in place
may need a bent starting pose. Choose an iteration budget and inspect
all reports before accepting a bake. See the [Blender example](../tests/blender.rs)
for the shared stem with two additional hinges.

### Animation benchmark

Run `cargo bench --locked --offline --bench animation` for one synthetic
minute at 60 Hz per size. Each frame changes the matched turns and the
four contact points. About a quarter of the joints ride a parent. The
benchmark checks the output address and every residual, and reports
median, p95 and p99 wall time. Motion generation, host calls, skinning
and I/O are excluded.

The first pass now evaluates only the pivots and their ancestors. The
solver reuses the accepted trial's residuals and Jacobian for the next
step, then reconstructs the complete pose once. Local back-to-back
measurements over 3,600 frames per size gave these times in microseconds.

| Joints | Four contacts median at `1485d12` | Updated median | Updated p95 | Updated FK median |
| ---: | ---: | ---: | ---: | ---: |
| 256 | 24.5 | 19.2 | 20.8 | 15.9 |
| 1,024 | 84.9 | 68.1 | 80.3 | 64.6 |
| 4,096 | 331.8 | 254.9 | 285.2 | 250.3 |

These are synthetic workloads with four short paths. Timings vary with
machine load. Iteration work grows with path lengths, active constraints
and the difficulty of the requested pose.
