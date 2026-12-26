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
| Target | Sparse quaternion keys, constrained hips and chest, 18 bones |
| Direct | Matched turns, two forearm twists and a shorter hair chain |
| Reach | Same proportions with two-link IK on both arms and both legs |
| Short | IK with arms angled down at rest and reduced from 60 to 51 cm |

## Coordinates and constraints

[The fixture](../tests/blender/fixture.py) creates mixed vertex groups,
linear skinning and moving parent objects. The receivers have different
rolls, aliases and reversed input order. Rotating a receiver under its
nonuniformly scaled parent produces shear in the world matrix. Reach
also has a mirrored parent. Every mesh has its own rotated, translated
and scaled bind frame.

A moving empty drives Copy Location on the hips and Copy Rotation on
the chest. Constraint influence varies from zero to one. At frame 25.5
the checker verifies the evaluated local transforms against the empty
and checks that they differ from the unconstrained channels.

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

## Sampling and baking

[The Blender adapter](../tests/blender/roundtrip.py) uses one timestamp
per row in both directions. It evaluates a quarter-frame grid and reserves
the odd eighths for validation. A separate set of samples resolves the
rapid change of elbow angle near full extension.

1. Estimate where wrist distance crosses the scaled reach limit, then
   correct the estimate with one more dependency graph evaluation. This
   fixture has symmetric arm flexion, so both arms share transition times.
2. Keep the straight pose and sample the bent side at 1/64-frame spacing
   for a quarter frame. Leave 0.01 frames of clearance from existing keys.
   Closer keys merged during Blender curve updates. The test checks key
   counts after each update.
3. Convert the solved absolute pose of each joint and its parent with
   `Bone.convert_local_to_pose`. Keep consecutive quaternions on the same
   hemisphere. Write complete linear curves in bulk.
4. Collapse constant channels within `1e-7`. For changing channels keep
   integer samples and split intervals where linear interpolation misses
   a sampled local component by more than `6e-5`. The held-out times
   are excluded from this calculation and from the saved curves.

This sampling policy belongs to the test adapter. Unison evaluates each
requested pose independently. The quarter-frame bake initially missed
an elbow by 14 mm at frame 61.125. Extra samples near the reach limit
corrected that error without keying the validation times.

## Verification and local results

[The checker](../tests/blender/verify.py) opens the saved scene and scrubs
backwards. It checks every Rust solve against target joints, half roll,
strand swing, scaled segment lengths and the nearest reachable wrist.
It separately compares Blender playback against those solves.

The skin reference transforms the original mesh points into armature space,
blends Rust deltas with the original vertex weights and applies the evaluated
armature world matrix. The other side uses Blender's evaluated mesh points
and the evaluated mesh world matrix. This catches a missing or doubled
object transform. Each position error is a Euclidean distance.

Blender 4.5.9 LTS and 5.1.2 each checked 47,253 bone matrices and 756,048
vertex positions across three receivers. The following maxima are rounded
up. The position limit applies to both joints and world-space vertices.

| Samples per rig | Worst joint (mm) | Worst skin (mm) | Position limit (mm) | Matrix component limit |
| --- | ---: | ---: | ---: | ---: |
| 97 integer frames | 0.0057 | 0.0063 | 0.02 | 0.00002 |
| 348 fractional bake samples | 0.204 | 0.224 | 0.5 | 0.001 |
| 384 held-out eighths | 0.743 | 0.828 | 1 | 0.003 |

The independent checks on fresh solves use `2e-5` metres or per matrix
component. Reach reported nine out-of-range requests near full extension.
With `with_reach_tolerance(1e-5)`, all 15,751 Reach transforms agreed
with Direct at Blender precision. Short clamped 790 of 3,316 requests.

The bake wrote 70,879 scalar keys across the receivers. Keying every
candidate would have written 253,650. In three local Blender 4.5 runs
on the same 769-time verification grid, bulk coordinate reads and array
operations reduced median check time from 6.84 to 1.77 seconds. This
measurement preceded the additional transition checks and excludes
process startup. Timings are diagnostic.

The limits describe these samples only. They give no continuous-time
guarantee near singularities. The fixture uses ordinary parenting,
linear skinning and symmetric flexion. Asymmetric constraint timing,
other inheritance modes and nonlinear skinning remain untested.
