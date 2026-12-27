# Blender round trip

Run the optional tests from the repository root with a local Blender
installation. Set `BLENDER` to the executable or leave it unset to use
`blender` on PATH. The verification script uses Blender's bundled NumPy.

```powershell
$env:BLENDER = 'C:/Program Files/Blender Foundation/Blender 5.1/blender.exe'
cargo test --release --locked --offline --test blender -- --ignored --nocapture
```

[The Rust test](../tests/blender.rs) prints a fresh directory under
`target/`. Open its `Unison.blend` and play the timeline. Frame 1 starts
a bend and reach. Frames 49 through 481 cover nine full turns with
uniform scaling. The lower trio follows a separate 64-frame cycle.
Each stage runs in a separate background process with factory startup
and automatic script execution disabled. All test files are synthetic.

| From left | Motion |
| --- | --- |
| Target | Sparse quaternion keys, constrained hips, chest and forearms, 18 bones |
| Direct | Matched turns, two forearm twists and a shorter hair chain |
| Reach | Same proportions with two-link IK on both arms and both legs |
| Short | IK with arms angled down at rest and reduced from 60 to 51 cm |

## Naming round trip

Run only the naming check with
`cargo test --release --locked --offline --test blender blender_naming -- --ignored --nocapture`.
The [fixture](../tests/blender/naming.py) saves a separate `Names.blend`
with 21 parented bones, a skinned mesh, keyed motion and a rotation constraint.
Rust reads the exported skeleton and checks correspondence, including
deferred twists, local strands and a review-only face group. It supplies
the ordered [rename plans](NAMING.md#inspect-decisions-and-preview-edits)
for the Studio convention and the return to default.

Blender applies each plan, saves and reloads the scene. The test verifies
bone and vertex group names in order and the constraint target. It compares
all pose matrix elements and mesh-local vertex coordinates at frames 1,
6.5, 12, 18.25 and 23 with absolute tolerance `2e-6` for single-precision
evaluation. The final names must equal the originals. Scene changes and
file access stay in the test harness.

## Overlapping chains

Below the four bipeds, Fork has two IK constraints with independently
animated goals. The left and right branches share a stem. At frame 9 the
test mutes each constraint in turn and requires the stem tip to move by
more than 10 mm each time. Follow has the same rest skeleton and no
constraints. Blender solves Fork and Unison transfers that evaluated pose
to Follow. The checker compares all five matrices with the live rig and
the reopened action at every timestamp.

Each two-link goal also compiles separately in Unison. Compiling both
together must return `Error::Limb(1)` in either order. The
[Rust tests](../tests/pose.rs) also check nested roots.

Bridge shortens the stem from 40 to 24.5 cm and replaces each branch
with two bent links. The test drives both added hinges from their
respective branch turns. A single `ContactPlan` adjusts the shared stem
and both paths to match Fork's evaluated tip heads simultaneously.
These are the positions Blender achieved, which can differ from the
requested IK control locations. Both contacts must meet a one-micrometre
tolerance in Rust on every frame. Reopening the action checks all seven
Bridge matrices and the two contacts against live Blender playback.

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
rapid change of elbow angle near full extension. Capture streams both
rigs from the same dependency graph evaluation at each sample. Rust
sorts the appended samples and writes the results in reverse time order.
The adapter bakes one rig at a time in forward order. Verification streams
the five receivers together, keeping only the current set of solved poses.

1. Find each arm's crossings of its reach limit independently. Interpolate
   the signed wrist distance, then correct the estimate with one fresh
   dependency graph evaluation. Round toward the straight side.
2. Keep the last straight pose and sample the bent side for one frame.
   Start at 1/64-frame spacing, doubling at 1/8, 1/4 and 1/2 frame.
   Merge overlapping windows and leave 0.01 frames of clearance from
   existing keys. Closer keys merged during Blender curve updates. The
   test checks key counts after each update.
3. Add odd sixteenths across the first and last eight-frame key intervals
   and the first and last frame of each elbow influence ramp. Keep the
   transition samples when the windows overlap. On this clip the extra
   samples reduced the worst held-out skin error from 0.827 to 0.426 mm.
4. Convert the solved absolute pose of each joint and its parent with
   `Bone.convert_local_to_pose`. Keep consecutive quaternions on the same
   hemisphere. Write complete linear curves in bulk.
5. Replace a nearly flat component with one midrange key if every sample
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

Each biped receiver has 360 vertices. The checker verifies that 48 have
three real bone groups and 32 have four. The head is a four-segment
B-Bone with straight mapping. Nine rings cover the five segment joints
and four midpoints. The first midpoint combines a split B-Bone weight
with two ordinary bones. At frame 9 the middle joint must bend at least
10 mm away from the straight axis.

Blender authors matching curve and roll controls on all four heads.
The checker projects each bind point onto the rest axis and divides the
head weight between neighboring segment joints. It computes the local
deformation once per sample from **Target's** segment matrices and
combines it with each receiver's Rust head delta. This checks the baked
receivers against the live target. Unison transfers the bone transform.
The host supplies the B-Bone channels.

The linear reference blends matrices. The nonlinear reference removes
the common positive scale, aligns quaternion signs with the largest
weight and blends rigid motion as dual quaternions. Both references
predict world positions using the mesh bind transform and armature world
matrix. The checker compares these with evaluated Blender mesh positions
in world space. A single effective transform must give the same result
in both modes within 0.02 mm. Each of the two-, three- and four-group
sets must show a difference above 1 mm on each rig. Peak separation
reached 80.74 mm with four groups.

Blender 4.5.9 LTS and 5.1.2 each checked 299,667 playback matrices across
five receivers and 9,380,880 vertex positions across the three bipeds and
two skinning modes. The table rounds up the worst biped errors across both
versions. Position limits apply to joints and both sets of vertices.
Positions use Euclidean distance. Follow and Bridge use the same matrix limits. Bridge contacts must also
meet the position limits. Their worst held-out error was 0.128 mm.

| Samples per rig | Joint (mm) | Linear (mm) | Preserve Volume (mm) | Position limit (mm) | Matrix component limit |
| --- | ---: | ---: | ---: | ---: | ---: |
| 481 integer frames | 0.0058 | 0.0063 | 0.0075 | 0.02 | 0.00002 |
| 1,942 fractional bake samples | 0.207 | 0.234 | 0.234 | 0.5 | 0.001 |
| 1,920 held-out eighths | 0.380 | 0.426 | 0.426 | 0.5 | 0.002 |

Fresh solves use a separate tolerance of `2e-5` metres or per matrix
component. Reach reported 81 out-of-range requests near full extension.
With `with_reach_tolerance(1e-5)`, all 82,517 Reach transforms agreed
with Direct at Blender precision. Short clamped 4,117 of 17,372 requests.
A constrained forearm at frame 16.875 previously exposed a bias in
estimating uniform scale from a single axis. The Rust regression rotates
the same perturbation through all three axes and checks both sides of
the acceptance threshold.

Across five actions, curve reduction retained 244,133 of 1,671,870
candidate scalar transform keys. These counts exclude separately authored
B-Bone controls. The limits apply to the sampled times. They give no
continuous-time guarantee near singularities. Curved rest mapping,
different B-Bone handles or segment counts, nonuniform bone scale during
playback and production assets remain outside this test.
