# Releasing Unison

Unison distributes releases through annotated Git tags. Cargo registry
publication is disabled. A release identifies a tested commit on `main`.

## Prepare the candidate

1. Review public API changes, matching rules, tolerances, Rust requirements
   and [dependency pins](docs/DEPENDENCIES.md). Set the package version in
   [Cargo.toml](Cargo.toml) and update the root lockfile.
2. Date the [changelog](CHANGELOG.md). Check [source history](docs/PROVENANCE.md),
   license notices and the contents of the release tree. Keep examples and
   fixtures synthetic.
3. Run the [verification suite](CONTRIBUTING.md#verification) and
   [archive rehearsal](docs/release.md). Include the affected Blender tests
   and [benchmarks](docs/PERFORMANCE.md). Record the compiler, platform,
   workload, results and any checks skipped.
4. Land the reviewed candidate on `main`. Confirm that **Check Unison**
   passed on the exact commit you intend to tag. Repeat the rehearsal if
   the release tree changed.

## Tag and verify

- Confirm the intended commit on `origin/main` and that the version tag
  is unused. When authorized, create an annotated `vMAJOR.MINOR.PATCH`
  tag on that commit and push that tag explicitly.
- Compare the remote tag's peeled commit with the tested SHA. Check the
  tag's workflow run. Resolve the tag by name in a new Cargo consumer
  with an empty Cargo home and no existing lockfile. For a public release,
  also verify the remote fetch without Git credentials.
- Check the resolved commit, build the consumer offline with its new
  lockfile and confirm there is one `contour-math`. Test the full commit
  as a Git `rev` before recommending it to consumers.
- Update the README install example and the relevant
  [downstream fixture](checks/downstream/Cargo.toml) once the revision
  is fetchable. A commit cannot contain its own final hash. Keep host
  manifest updates in their own repositories.

The repository rules block deletion and force pushes on `main`. They
block changes and deletion for `v*` tags. Correct a released defect in
a new version. Keep existing tags available to pinned consumers.
