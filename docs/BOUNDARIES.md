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

| Operation | Owner |
| --- | --- |
| Validate hierarchies, match joints and chains, compute retargeting transforms | Unison |
| Compile [naming profiles](NAMING.md), analyze labels and preview rename conflicts | Unison |
| Choose conventions, store profile text, rename objects and update references | Application |
| Read files, evaluate scenes, convert coordinates and apply edits | Application or format adapter |
| Calculate weight summaries, select thresholds and supply attachment votes | Application |
| Project, fill and smooth weights or deform vertices | Geometry and skinning library such as [Contour](https://github.com/tonewright/contour) |
| Fit garments, apply corrections or simulate secondary motion | Fitting or simulation tools |
| Store rig identities, overrides and presets, and resolve ambiguous results | Application |

Unison accepts the same in-memory data from an editor or a batch converter.
The [consumer example](../examples/consumers.rs) shows how each can
interpret the same correspondence.
