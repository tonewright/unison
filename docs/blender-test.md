# Blender round trip

Run the optional test from the repository root with a local Blender
installation. Set `BLENDER` to the executable or leave it unset to use
`blender` on PATH. The verification script uses Blender's bundled NumPy.

```powershell
$env:BLENDER = 'C:/Program Files/Blender Foundation/Blender 5.1/blender.exe'
cargo test --release --locked --offline --test blender -- --ignored --nocapture
```

[The Rust test](../tests/blender.rs) prints a fresh directory under
`target/`. Open its `Unison.blend` and play the timeline. Frame 1 starts
a bend and reach. Frame 49 starts a full turn with uniform scaling.
Each stage runs in a separate background process with factory startup
and automatic script execution disabled. All test files are synthetic.

| From left | Motion |
| --- | --- |
| Target | Sparse quaternion keys, constrained hips, chest and forearms, 18 bones |
| Direct | Matched turns, two forearm twists and a shorter hair chain |
| Reach | Same proportions with two-link IK on both arms and both legs |
| Short | IK with arms angled down at rest and reduced from 60 to 51 cm |

## Coordinates and constraints

[The fixture](../tests/blender/fixture.py) creates mixed vertex groups,
moving parent objects and two skinning modes. The receivers have different
rolls, aliases and reversed input order. Rotating a receiver under its
nonuniformly scaled parent produces shear in the world matrix. Reach
also has a mirrored parent. Every mesh has its own rotated, translated
and scaled bind frame.

A moving empty drives Copy Location on the hips and Copy Rotation on
the chest. Constraint influence varies from zero to one. At frame 25.5
the checker verifies the evaluated local transforms against the empty
and checks that they differ from the unconstrained channels. Separate
elbow controls peak at frames 10.5 on the left and 39.5 on the right.
At each peak the opposite control is inactive. The checker verifies the
actual forearm rotation and that only one wrist is within Short's reach.

At each requested time, capture reads the evaluated pose in armature
space. Rust composes each pose with its inverse rest matrix. It prepares
correspondences, aligns with `Fit::Preserve`, binds twists and strands
and calls `pose_into` with a reusable workspace per receiver. Object
placement stays outside the [pose API](pose.md).

For a negative control the fixture initially gives Target a sheared
world transform too. At frame 12.5 partial rotation influence produces
a nonuniform chest delta in armature space. The Rust test requires
`Error::Frame` at that joint. The full motion uses uniform scale on
Target and its parent. All three receivers retain their complex placement.

## Inheritance

Direct uses default parenting. Reach and Short change scale inheritance
on both arms, turn off rotation inheritance on the right elbow and disable
local location on the hips. At frame 65 the checker compares the local
channels with Direct. Different local rotation, scale and translation
values must still reconstruct the intended model-space pose.

A separate probe scales the chest by (1.4, 0.8, 1.12) before capture,
then restores the rig. The arm is a rotated child and the elbow is a
grandchild below a sheared parent. Rust checks the twelve evaluated
deltas individually so a rejected ancestor cannot mask the child's result.

| Blender scale mode | Arm | Elbow |
| --- | --- | --- |
| `FULL`, `FIX_SHEAR`, `ALIGNED` | Rejected | Rejected |
| `AVERAGE` | Uniform scale 1.07848 | Uniform scale 1.07848 |
| `NONE` | Unit scale | Unit scale |
| `NONE_LEGACY` | Unit scale | Rejected |

These results describe the probe's transforms. Unison validates the
resulting motion and has no Blender mode table. Even when a child passes
in isolation, a referenced nonuniform parent still fails frame validation.

## Sampling and baking

[The Blender adapter](../tests/blender/roundtrip.py) uses one timestamp
per row in both directions. It evaluates a quarter-frame grid and reserves
the odd eighths for validation. A separate set of samples resolves the
rapid change of elbow angle near full extension.

1. Find each arm's crossings of its reach limit independently. Interpolate
   the signed wrist distance, then correct the estimate with one fresh
   dependency graph evaluation. Round toward the straight side.
2. Keep the last straight pose and sample the bent side for one frame.
   Start at 1/64-frame spacing, doubling at 1/8, 1/4 and 1/2 frame.
   Merge overlapping windows and leave 0.01 frames of clearance from
   existing keys. Closer keys merged during Blender curve updates. The
   test checks key counts after each update.
3. Convert the solved absolute pose of each joint and its parent with
   `Bone.convert_local_to_pose`. Keep consecutive quaternions on the same
   hemisphere. Write complete linear curves in bulk.
4. Replace a nearly flat component with one midrange key if every sample
   is within `5e-7` of it. Keep integer samples on changing channels.
   Split each interval at the largest sampled error until the local
   component error is at most `6e-5`. Verify that the saved curves contain
   no held-out keys.

This sampling policy belongs to the test adapter. With asymmetric
constraints, following only the left wrist missed the right elbow by
18 mm at frame 43.375. Both arms now stay within the playback limits.

## Verification and local results

[The checker](../tests/blender/verify.py) opens the saved scene and scrubs
backwards. It checks every Rust solve against target joints, half roll,
strand swing, scaled segment lengths and the nearest reachable wrist.
It separately compares Blender playback against those solves.

[The skin checker](../tests/blender/skinning.py) compares both modifiers
on identical vertex data. The saved scene uses linear blending on Direct
and Preserve Volume on Reach and Short. The checker creates the opposite
variant in the verification process only. Neither skinning algorithm is
part of the Rust library.

The linear reference blends the Rust matrices with the vertex weights.
The nonlinear reference extracts the shared positive scale, aligns
quaternion signs and blends the rigid motion as dual quaternions. Both
references use the mesh bind transform and the evaluated armature world
matrix. Their predictions are compared to Blender's deformed vertices
transformed by the evaluated mesh world matrix. Vertices with a single
influence must agree across the two modifiers within 0.02 mm. Vertices
with mixed weights must demonstrate a difference above 1 mm somewhere on
each rig. The largest observed difference between modes was 15.68 mm.

Blender 4.5.9 LTS and 5.1.2 each checked 49,419 bone matrices and
1,581,408 vertex positions across three receivers and two skinning modes.
The table rounds up the worst errors across both versions. Position limits
apply to joints and both sets of vertices. Positions use Euclidean distance.

| Samples per rig | Joint (mm) | Linear (mm) | Preserve Volume (mm) | Position limit (mm) | Matrix component limit |
| --- | ---: | ---: | ---: | ---: | ---: |
| 97 integer frames | 0.0057 | 0.0062 | 0.0075 | 0.02 | 0.00002 |
| 386 fractional bake samples | 0.195 | 0.207 | 0.207 | 0.5 | 0.001 |
| 384 held-out eighths | 0.758 | 0.842 | 0.842 | 1 | 0.003 |

The fresh solves use a separate tolerance of `2e-5` metres or per matrix
component. Reach reported 15 out-of-range requests near full extension.
With `with_reach_tolerance(1e-5)`, all 16,473 Reach transforms agreed
with Direct at Blender precision. Short clamped 720 of 3,468 requests.
A constrained forearm at frame 16.875 exposed a bias in estimating uniform
scale from a single axis. The [Rust regression](../tests/pose.rs) rotates
the same perturbation through all three axes and checks both sides of
the acceptance threshold.

Collapsing numerical noise and splitting curves at the worst local error
reduced the same animation from 72,785 to 44,787 scalar keys. A dense bake
of every candidate would use 275,310 keys. The checker reads coordinates
in bulk and reuses the weights shared by each ring of vertices.

These limits apply to the sampled times. They give no continuous-time
guarantee near singularities. The nonlinear reference assumes one or two
influences per vertex and a common uniform scale. Per-bone nonuniform
motion, segmented B-Bones and production assets remain outside this test.
