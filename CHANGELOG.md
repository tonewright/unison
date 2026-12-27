# Changelog

## Unreleased

- Route incomplete default limb twists and unparsed legacy local groups
  to review before exact, position or ancestor fallback.

- Reduced allocations and repeated label reads when previewing matches
  against a cached target.

- Fixed cross-profile matches between twists on different limbs and
  ordinary joints that reuse a twist role.

- Added single-row translation and a Studio profile. Rename previews flag
  changes in strand kind or twist limb. Local names cannot supply IK landmarks.
- Added a synthetic Blender rename round trip with animation, constraints
  and skinning plus mixed naming benchmarks.

- Added joint helper templates and typed review reasons. The default and
  legacy profiles keep pelvis and numbered neck segments distinct.

- Added reversible local chain and joint addresses, optional side templates
  and review-only groups for face labels.
- Prevented local numbers and irregular twists from silently matching by
  spelling in the default profile. Added thigh and calf twist policies.
- Added [author-defined bone naming](docs/NAMING.md), optional TOML input,
  profile detection and rename previews. Matching, intake and pose setup
  share analyzed names. Plain skeletons retain the existing rules.
- Moved built-in conventions into editable TOML files. Hosts can use
  `profiles::DEFAULT_TOML` as a starting point for project profiles.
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
