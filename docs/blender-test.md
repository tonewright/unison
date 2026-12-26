# Blender round trip

Run the optional integration test from the repository root. Set
`BLENDER` to an executable path or let it use `blender` on PATH.

```powershell
$env:BLENDER = 'C:/Program Files/Blender Foundation/Blender 5.1/blender.exe'
cargo test --release --locked --offline --test blender -- --ignored --nocapture
```

The test prints a fresh directory under `target/`. Open its
`Unison.blend` and play the timeline. Frame 1 starts a bend and reach.
Frame 49 starts a full turn with uniform scaling. The four armatures
are offset for viewing. All comparisons use armature space in metres.

| From left | Motion |
| --- | --- |
| Target | Sparse quaternion keys on an 18-bone animated rig |
| Direct | Matched turns, two forearm twists and a shorter hair chain |
| Reach | Same proportions with two-link IK on both arms and both legs |
| Short | IK with arms angled down at rest and reduced from 60 to 51 cm |

## What runs

[The Rust test](../tests/blender.rs) launches [the fixture script](../tests/blender/roundtrip.py)
in three separate background Blender processes with factory startup and
automatic script execution disabled. Only synthetic files in that run's
directory are opened. The test owns its temporary text formats and file I/O.

1. Blender creates the rigs, mixed vertex groups and armature modifiers.
   It exports rest frames, shared weight mass and evaluated target poses.
   The receiving rows are reversed, use aliases and have different bone rolls.
2. Rust prepares the correspondences, aligns with `Fit::Preserve`, binds
   twists and free strands and compiles one plan per receiver. It feeds
   absolute posed frames times inverse rest frames to `pose_into`, reusing
   a workspace. The test opts into a relative reach tolerance of `1e-5`.
   [Pose conventions](pose.md) describe the in-memory API.
3. Blender converts original-rest-to-posed deltas into local channels with
   `Bone.convert_local_to_pose`, keeps consecutive quaternions in the same
   hemisphere and writes each action curve in bulk.
4. A fresh process opens the bake and evaluates the frames backwards.
   It compares evaluated bone matrices and linear skin positions to the
   Rust predictions. Separate checks use the animated target to verify
   structural joints, half roll, strand swing, scaled limb lengths and
   the nearest reachable wrist position. The test fails above `2e-5`
   per matrix component or `2e-5` metres per position.

## Observations

Local runs on Blender 4.5.9 LTS and 5.1.2 each checked 97 frames,
5,529 baked deltas and 88,464 vertex positions. The largest matrix
component difference was below `8.8e-6` and the largest skin difference
was below 0.006 mm. Short clamped 102 of 388 requests. Reach clamped none.

The first run exposed small opposing axis errors in evaluated thigh
matrices and amplification of knee noise by IK. The [Rust regressions](../tests/pose.rs)
exercise both cases without requiring Blender. On this fixture the Blender
5.1 bake stage took a median 0.16 s with bulk curves versus 0.47 s with
individual key insertion over three local runs each, excluding process
startup. Timings are diagnostic.

Coverage is limited to integer frames, ordinary parenting, linear skinning
and positive uniform motion scale. A useful next test would compare
subframe interpolation under animated constraints and nontrivial object
transforms. No external assets or host integrations are required.
