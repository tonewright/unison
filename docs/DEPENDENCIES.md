# Dependencies

The [library manifest](../Cargo.toml) pins the only default dependency,
[Contour math](https://github.com/tonewright/contour/tree/bd59b3a6f84f0dcda20d31dd82c4e67c1fcaf96c/crates/math).
Unison exposes its `Affine` as `unison::pose::Affine`. A second Git revision
produces a distinct Rust type even if Cargo reports the same package version.

For Unison 0.1.0, use this declaration if your application needs math directly.

```toml
[dependencies]
contour-math = { git = "https://github.com/tonewright/contour", rev = "bd59b3a6f84f0dcda20d31dd82c4e67c1fcaf96c" }
```

Use the same URL and revision for other Contour crates. The
[downstream compatibility check](downstream.md) is a separate Cargo workspace.
It adds `contour-skin` for its tests. The default library build depends only on math.

The development branch adds an optional `toml` feature. It uses Serde
and the TOML parser for strict decoding of [profile text](NAMING.md).
The lockfile includes these packages. The built-in profiles and Rust
builder work without enabling the feature.

## Verify a dependency update

1. Choose a fetchable commit. Change the library manifest and regenerate
   its lockfile. Review the resolved sources with `cargo tree --locked`.
2. Run the [library checks](../CONTRIBUTING.md#verification). Compare
   synthetic transforms, tie decisions and any affected tolerances.
3. In the consumer, check `cargo tree --locked -i contour-math`. Expect one
   package shared by the library and the application.
4. Keep release fixtures pinned to the release they describe. Update a
   downstream fixture when its new library revision is fetchable. Make
   changes to host manifests in their own repositories.

CI uses [Rust 1.95.0](../rust-toolchain.toml) with rustfmt and Clippy.
Python 3.10 or later runs the verification script with the standard
library. Blender is optional for the [round trip](blender-test.md).
