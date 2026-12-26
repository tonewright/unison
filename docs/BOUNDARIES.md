# Skeleton data and ownership

## Coordinates

Supply absolute model-space rest frames in metres. +Z points up, +X points
to the subject's left and −Y points forward. Store the linear part by row
and multiply column vectors. A point in joint coordinates maps to
`basis * point + head`. Compose parent-local frames and convert inverse bind
data in the adapter before constructing a `Rest`.

The skeleton accepts a missing frame or a head without a basis. Leave
unmeasured positions absent. An origin at zero is a measured position.
Skeleton validation rejects nonfinite components. A finite singular basis
can pass validation but cannot be inverted for a pose.

## Row indices and direction

| Operation | Source | Target |
| --- | --- | --- |
| Correspondence | One outcome per input row | Candidate or matched joint indices |
| Weight transfer in a host | Donor groups | Receiving rig |
| Pose retargeting | Rig that receives motion | Rig that supplies motion |

Keep indices with the rig revision that produced them. A parent can follow
its child. Multiple roots, duplicate names and empty forests are valid.
Invalid parents and cycles fail construction. On a rig edit, rebuild the
affected index and plans and revalidate stored choices. An unchanged name
can have a different rest frame.

For animation, pass model-space transforms that map target rest points to
the current pose. Read the [frame contract](pose.md#each-animation-frame)
before converting local transforms or composing alignment with motion.

## Ownership

| Owner | Responsibility |
| --- | --- |
| Unison | Analyze hierarchies, recognize bone roles, match joints and chains, and compute retargeting transforms. |
| Contour | Supply math primitives, geometry, skinning, weight projection, seam matching, filling and smoothing. |
| Cadenza | Fit garments and own morphs and corrections. |
| Legato | Simulate secondary motion. |
| Inlay | Own GLB storage and glTF skin accessors, including inverse bind matrices. |
| Maestro | Read Blender scenes, present matches and apply edits through Blender. |
| Overtone | Own game tables, character identity, palette decoding, formats, locks, writes and derive. |
| Borrow | Coordinate conversion of a donor mod into a target mod, including its pieces, materials and authoring choices. |

Maestro and Borrow can consume the same matching logic independently. Unison takes data in memory and has no dependency on either workflow. File decoding, game discovery and mod persistence belong to callers.

The host chooses matching thresholds, region IDs, author overrides and
how to handle unresolved joints. It retains rig identities, source data,
preset storage and the final decision to apply an edit.
