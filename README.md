# Unison

Unison is a planned Rust library for skeleton analysis, rig matching and retargeting. The first goal is to let two tools agree on how a source rig maps to a target rig without either tool having to run the other's workflow.

## First use case

Given two rest skeletons, match their bones. A caller supplies joint names, parent relationships, rest transforms in a common coordinate system and optional evidence from a weighted mesh. A caller can explicitly pair a bone or leave it unmapped.

Return the correspondence and the reason for each match. Report ambiguous and unmapped bones so an editor can ask for a decision before changing a mesh. Keep source and target indices stable.

## Boundaries

| Owner | Responsibility |
| --- | --- |
| Unison | Analyze hierarchies, recognize bone roles, match joints and chains, and compute retargeting transforms. |
| Contour | Compute geometry, project and transfer surface weights, and select and normalize influences. |
| Inlay | Read and write glTF nodes, skins, accessors and inverse bind matrices. |
| Maestro | Read Blender scenes, present matches and apply edits through Blender. |
| Overtone | Resolve game-specific reference data, palettes and limits, and own mod locks and writes. |
| Borrow | Coordinate conversion of a donor mod into a target mod, including its pieces, materials and authoring choices. |

Maestro and Borrow can consume the same matching logic independently. Unison takes data in memory and has no dependency on either workflow. File decoding, game discovery and mod persistence belong to callers.

## First compatibility checks

Use small synthetic rigs to verify exact matches, renamed bones, explicit exclusions, twist bones, unnamed chains and ambiguous pairs. Compare results with existing mesh intake and borrowing behavior before migrating either consumer.
