# Design decisions

Search this index for the operation you are changing. Follow the links
for the detailed rules, limits and tests.

## Preserve input order

A joint index identifies one row of one rig revision. Names can repeat
and parents can appear later. Traversal may require parent-first order,
but reordering the public rows would break host buffers and choices.
See [row indices](docs/BOUNDARIES.md#row-indices-and-direction) and
[validation tests](tests/skeleton.rs).

## Report equal evidence

Many source joints may correspond to one target. Equal candidates remain
visible in target index order so a change in input order cannot decide a
tie. Hierarchy narrowing is optional because some imports omit parents.
Use explicit choices for author decisions. See [matching rules](docs/compatibility.md#direct-matcher-limits)
and [matching fixtures](docs/downstream.md#reading-the-fixtures).

## Keep spelling separate from identity

Authors can use different labels for the same role and identical labels
for unrelated roles. [Naming profiles](docs/NAMING.md) resolve labels on
each rig independently. The matcher compares roles, sides and segments.
Keeping original names makes exact ties and rename conflicts reviewable.
Existing callers keep the [plain matcher](docs/compatibility.md#direct-matcher-limits).

## Ship editable conventions

The bundled [default](profiles/default.toml) and the other public conventions
use the author profile schema. Cargo builds them from their files so the
default library needs no runtime parser or paths. Tests compare each bundled
definition with the runtime TOML loader. Historical matching has a separate
[import table](profiles/compatibility/imports.toml) because its inputs
combine several dialects and its precedence is part of the released API.

## Keep local numbers on their rig

A strand label can be reversible without identifying a strand on another
skeleton. [Local addresses](docs/NAMING.md#two-numbers-on-a-local-chain)
keep chain and joint numbers in the evidence. Weighted correspondence
uses attachment and structure. Face groups remain available for review.
Joint helpers carry placement independently of their spelling and
receive pose shares from the caller's weight evidence. The host chooses
any segment collapse and applies approved edits.

## Separate recognition from edits

Weight summaries and attachment votes are sufficient for chain analysis.
Keeping the mesh in the caller lets multiple hosts use the same matcher.
Branch comparisons retain competing longest paths where they disagree.
See [weighted recognition](docs/compatibility.md#weighted-recognition)
and [asymmetric forks](docs/compatibility.md#asymmetric-forks).

## Compile the rig once

Choose structural drivers and align rest frames when bindings change.
Keep per-frame buffers in a separate workspace so callers can reuse the
same plan across independent streams. Overlapping contacts need a shared
solve. Check the residuals before applying a pose. See [plans and frame inputs](docs/pose.md)
and [animation measurements](docs/pose.md#animation-benchmark).

## Share the math type

The public pose API exposes Contour's affine transform. Keep the Git
source aligned across consumers to avoid distinct types with the same
name. See [dependencies](docs/DEPENDENCIES.md).
