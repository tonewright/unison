# Verify a release candidate

Use these checks before [tagging a release](../RELEASING.md). The root
build fetches the pinned public Contour commit. It needs no host checkout.
The [downstream check](downstream.md) builds against the tagged Unison release.

## Check the working tree

Follow [the setup instructions](../CONTRIBUTING.md#verification) to populate
Cargo's cache. Run from the repository root with Python 3.10 or later.

```sh
python scripts/verify.py
python scripts/verify.py --bench
```

The second command adds all [five benchmarks](PERFORMANCE.md) to the
standard suite. Cargo runs offline after the initial fetch.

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

The verifier does not tag, publish, push or change any host repository.
