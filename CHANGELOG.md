# Changelog

## [0.2.1](https://github.com/tonewright/unison/tree/v0.2.1) · 2026-12-28

Unison now uses [Contour v0.2.0](https://github.com/tonewright/contour/releases/tag/v0.2.0).
Applications that use Contour directly should [update all Contour pins together](docs/DEPENDENCIES.md#choose-the-matching-pin)
so `unison::pose::Affine` and `contour_math::Affine` remain the same Rust type.

- Kept the Rust 1.95 requirement, matching rules and pose tolerances unchanged.
- Added a hierarchy matching example and clarified profile loading and solver limits.
- Strengthened the synthetic Blender checks for incomplete pose output.

## [0.2.0](https://github.com/tonewright/unison/tree/v0.2.0) · 2026-12-27

Rust 1.95 and the Contour math v0.1.0 pin are unchanged. Existing callers
can keep using plain skeletons with the v0.1.0 matching rules.

- Added opt-in [bone naming profiles](docs/NAMING.md) with detection,
  translation and collision-aware rename previews.
- Defined the built-in conventions in editable TOML. Hosts can start from
  `profiles::DEFAULT_TOML` or load a project file with the optional
  `toml` feature.
- Preserved both numbers in local chain labels without using them as
  cross-rig identities or IK landmarks. Face groups remain review-only.
- Added joint helper placements and lower-limb twists. Profiled matching
  distinguishes twist drivers, pelvis and numbered neck segments.
  Incomplete default limb twists and unsupported legacy local labels
  require review.
- Reduced allocations and repeated label reads for cached matching.
- Added mixed naming benchmarks and a synthetic Blender rename round
  trip with animation, constraints and skinning.
- Added Linux and Windows verification on GitHub Actions and a separate
  check against the released Git dependency.
- Added installation, integration and contributor guides.
- Renamed the pinned consumer workspace to `checks/downstream` and
  documented intake decisions using the Rust API.

## [0.1.0](https://github.com/tonewright/unison/tree/v0.1.0) · 2026-12-26

First private Git release. Requires Rust 1.95 and uses Contour math 0.1.0.

- Validate rest skeletons with stable indices, multiple roots and optional frames.
- Match names and aliases with explicit overrides, exclusions, twist policies
  and optional hierarchy evidence. Inspect unresolved rows and ties.
- Identify weighted strands, compare branched chains and prepare imported rigs.
- Align rest poses, transfer motion between different proportions and solve
  limb reaches or simultaneous point contacts.
- Verify synthetic rigs with Rust examples, benchmarks and optional Blender
  round trips.
