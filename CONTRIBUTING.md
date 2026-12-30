# Contributing to Unison

Read the [shared guide](CLAUDE.md), [code of conduct](https://github.com/tonewright/.github/blob/main/CODE_OF_CONDUCT.md)
and [library boundaries](docs/BOUNDARIES.md). Report sensitive problems
[privately](SECURITY.md).

Start with a small rig or animation that reproduces the problem. Include
the expected and observed rows or transforms, units and relevant options.
Use synthetic inputs throughout. For a change to an imported rule, check
the [reference comparisons](docs/PROVENANCE.md) and explain any differences.

For a matching issue, include the revision, Rust version and platform. Give synthetic rows in order
with parent indices, rest coordinates, units and options. For motion, specify the frame and
transform direction. Identify the affected indices and the error or numerical difference.

## Verification

Use rustup and Python 3.10 or later. The [toolchain file](rust-toolchain.toml)
selects Rust 1.95.0, rustfmt and Clippy. From the repository root, run

```sh
cargo fetch --locked
python scripts/verify.py
```

The verifier checks dependencies, formatting, compilation, debug and
release tests, doctests, Clippy, rustdoc and executable examples. It runs
Cargo offline after the fetch. Tests and Clippy also cover the optional
`toml` feature.

| Change | Additional check |
| --- | --- |
| Names, overrides or ancestry | `cargo test --locked --offline --test correspondence` and the [matching fixtures](docs/downstream.md) |
| [Naming profiles](docs/NAMING.md) | `cargo test --locked --offline --all-features --test naming --test named_rigs --test rename` |
| Chains or attachment evidence | `cargo test --locked --offline --test weighted --test branches --test intake` |
| Poses or contacts | `cargo test --locked --offline --test pose` and the [Blender round trip](docs/blender-test.md) when available |
| Hot loops or allocation | `python scripts/verify.py --bench` and [measurement guidance](docs/PERFORMANCE.md) |
| Distribution | `python scripts/verify.py --archive` after committing the change |

[Check Unison](.github/workflows/check.yml) runs on branch pushes, version
tags, pull requests to `main` and manual dispatch. Windows checks the working
tree. Linux checks a source archive, builds an independent consumer and
runs the [pinned integration tests](docs/downstream.md). A manual run also
executes the five benchmarks on Linux. Blender runs locally.

## Submit a change

Keep the diff focused. Include the regression case, affected contracts
and verification results. Call out any changes to public enum variants,
defaults, error handling or numeric tolerances. Update the relevant guide
and [changelog](CHANGELOG.md) for caller-visible changes. Remove generated
artifacts and local paths before opening a pull request.
