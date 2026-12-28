# Dependencies

The [library manifest](../Cargo.toml) pins the only default runtime dependency,
[Contour math](https://github.com/tonewright/contour/tree/e27d284bd463e72eddfbbd90c644628645e6f1f4/crates/math).
Unison exposes its `Affine` as `unison::pose::Affine`. A second Git revision
produces a distinct Rust type even if Cargo reports the same package version.

## Choose the matching pin

For Unison v0.2.1, use Contour v0.2.0. If your application uses math
directly, add the same Git source as Unison.

```toml
[dependencies]
contour-math = { git = "https://github.com/tonewright/contour", rev = "e27d284bd463e72eddfbbd90c644628645e6f1f4" }
```

The [Unison v0.2.0 release](https://github.com/tonewright/unison/releases/tag/v0.2.0) still uses Contour
v0.1.0. Keep this earlier pin when building against that tag.

```toml
[dependencies]
contour-math = { git = "https://github.com/tonewright/contour", rev = "bd59b3a6f84f0dcda20d31dd82c4e67c1fcaf96c" }
```

Use the same URL and revision for every Contour crate in a build,
including `contour-skin` and `contour-weights` if present. The
[downstream compatibility check](downstream.md) is a separate Cargo workspace.
It adds `contour-skin` for its tests. The default library links only math.

Unison uses the TOML parser at build time. The
[build script](../build.rs) converts the shipped conventions into Rust
expressions under Cargo's output directory. The optional `toml` feature
links the parser and Serde to decode [project profiles](NAMING.md) at
runtime. The verifier checks the normal and build graphs separately.

## Verify a dependency update

1. Choose a fetchable commit. Change the library manifest and regenerate
   its lockfile. Review the resolved sources with `cargo tree --locked`.
2. Run the [library checks](../CONTRIBUTING.md#verification). Compare
   synthetic transforms, tie decisions and any affected tolerances.
3. In the consumer, run `cargo tree --locked -d` to check for duplicates.
   Run `cargo tree --locked -i contour-math` to confirm that the library,
   the application and any other Contour crates share one math package.
4. Keep release fixtures pinned to the release they describe. Update a
   downstream fixture when its new library revision is fetchable. Make
   changes to host manifests in their own repositories.

CI uses [Rust 1.95.0](../rust-toolchain.toml) with rustfmt and Clippy.
Python 3.10 or later runs the verification script with the standard
library. Blender is optional for the [round trip](blender-test.md).
