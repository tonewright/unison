# Private release rehearsal

Unison is a Rust 2024 library. Rust 1.95 is the declared minimum and
matches the pinned Contour math crate. Tests and examples are synthetic.
Consumers need access to the pinned Contour repository or a populated
Cargo cache. Neither host is needed to build or test the library.

## Check the working tree

Install rustfmt and Clippy for the selected toolchain. On a new machine,
populate Cargo's cache with `cargo fetch --locked` using authorized
repository access. Run from the repository root with Python 3.10 or later.

```sh
python scripts/verify.py
python scripts/verify.py --bench
```

The first command checks the resolved dependency graph, license and
publication settings, formatting, build, debug and release tests including
README examples, Clippy on all targets, rustdoc with warnings denied and
each executable example. Cargo runs offline. The second command adds all
five benchmarks. Compare measurements on the same machine under similar
load. Timings are observations, with no speed threshold in the test suite.

Use `--blender` once per installed executable to include the isolated
[Blender round trip](blender-test.md). For example, on Windows use

```powershell
python scripts/verify.py --blender 'C:/Program Files/Blender Foundation/Blender 4.5/blender.exe' --blender 'C:/Program Files/Blender Foundation/Blender 5.1/blender.exe'
```

## Verify a committed source archive

```sh
python scripts/verify.py --archive
```

This checks local Git HEAD. It excludes uncommitted changes, Git history
and ignored build outputs. The verifier extracts a fresh source ZIP,
runs the same checks there, and builds a temporary consumer with only
the extracted Unison library in its dependency list. That consumer runs
[the contacts example](../examples/contacts.rs) without a direct math or
host dependency. The temporary directory is removed after checking.
A passing archive is retained in `target/release-check/unison-<commit>.zip`.
The archive contains source and Cargo.lock. It does not vendor Contour.
Optional benchmark and Blender flags work on this command too.

## Before selecting a revision

- Review `git diff` and the archive contents for private paths, assets,
  generated scenes and host dependencies. Keep the GPL-3.0-or-later
  [license](../LICENSE) and the [matching](compatibility.md) and
  [pose](pose.md) provenance with the source.
- Review public enum changes with consumers that match exhaustively.
  Keep original row indices and surface unresolved decisions. Verify
  coordinate conversion, weight ownership and transform composition
  at the host boundary. Rebuild plans when rest data or bindings change.
- Record the full commit, toolchain, test results, Blender versions and
  benchmark workload. Keep any host pin change separate. Synthetic tests
  cannot establish compatibility with all production rigs.

## Distribution status

Cargo publication is disabled. The library uses the exact Git revision
of `contour-math` in Cargo.toml and Cargo.lock. Cargo registry packaging
requires a version requirement and strips Git sources from the package
manifest. A registry release needs a separately approved dependency and
distribution strategy. Preserve the Git pin for this private workflow.
The verifier does not tag, publish, push or change any host repository.
