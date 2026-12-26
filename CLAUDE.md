# Working in Unison

Unison is one Rust library. It accepts skeletons and evidence in memory
and returns decisions or transforms. The separate workspace under
`checks/` exercises a released version as a consumer.

## Before changing code

1. Inspect `git status --short`, the affected caller and the smallest
   test that demonstrates the behavior. Preserve unrelated edits.
2. Search [DECISIONS.md](DECISIONS.md) and follow the relevant guides.
   Check [source history](docs/PROVENANCE.md) before changing an imported
   rule. Record any deliberate difference from the reference.
3. Identify the owner using [the boundary table](docs/BOUNDARIES.md#ownership).
   Work on a focused branch. Use a separate worktree for concurrent
   changes to the same repository.

## Keep one implementation of each rule

- Fix a defect where the decision is made. Share matching, ancestry and
  transform logic across entry points. Keep modules focused on one job.
- Keep dependencies pointing from consumers to Unison. Leave scene
  evaluation, file formats, game tables, weight projection, UI and
  authoring policy in their owning projects. Use the existing Contour
  primitives and [pinned Git source](docs/DEPENDENCIES.md).
- Preserve source order, many-to-one matches, exclusions, reasons and
  ties. Missing evidence stays absent. Never break a tie by iteration
  order. Keep caller-selected thresholds out of naming rules.
- State the coordinate space, units and direction of each transform.
  Separate setup per rig from per-frame work. Keep scratch storage in
  the caller's workspace. Preserve error behavior when reusing buffers.
- Keep Rust safe. Document public APIs with the inputs, result order,
  limits and errors a caller needs. Explain non-obvious choices near
  the implementation. Preserve copyright, license and SPDX notices.

## Prove the change

Start a fix with a small synthetic case that exposes the failure. Assert
exact indices, ordered candidates and typed reasons. For numeric results,
state what the tolerance measures and why it is appropriate. Exercise
reordered rows and missing evidence when changing matching, and failed
frames followed by successful reuse when changing a solver.

Measure performance before and after on the same fixtures, machine and
profile. Separate plan construction from repeated calls. Keep wall-clock
thresholds out of correctness tests. Use only synthetic fixtures. Store
generated scenes, reports and archives under `target/`. Keep personal
paths, private assets and run logs out of commits.

Run the applicable [verification steps](CONTRIBUTING.md#verification).
Report the revision, checks run, skipped checks and remaining limits.
Check compatibility with a released consumer separately from the
working tree. Updating a host pin is a separate task.

## Write for callers

Use short sentences and concrete operations. Put the first working
example in the [README](README.md), procedures in the workflow guides,
contracts in rustdoc and design reasons in the decision index. Link to
the page that owns a fact. Fix stale docs in the same change and put
release history in the [changelog](CHANGELOG.md).

Keep each commit focused on one change. Use a present-tense Conventional
Commit subject of at most 72 characters. Explain the cause, observable
effect, evidence and limits in the body when the subject is insufficient.
Follow [the release guide](RELEASING.md) for an authorized release.
Keep changes to other repositories, remote settings and releases within
the user's request.
