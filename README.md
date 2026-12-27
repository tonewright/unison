# Unison

[![Check Unison](https://github.com/tonewright/unison/actions/workflows/check.yml/badge.svg?branch=main&event=push)](https://github.com/tonewright/unison/actions/workflows/check.yml)
[![License GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)
[![Rust 1.95 or later](https://img.shields.io/badge/rust-1.95%2B-orange)](Cargo.toml)

Match joints between skeletons, identify weighted bone chains and retarget poses in Rust.
Unison works on joint names, parent indices, rest frames and weight summaries in memory.
Your application reads the rig, converts coordinates and applies the results.

## Install

Unison 0.2.0 requires Rust 1.95 or later. Cargo fetches it from Git.
Add the commit behind [v0.2.0](https://github.com/tonewright/unison/tree/v0.2.0) to `Cargo.toml`.

```toml
[dependencies]
unison = { git = "https://github.com/tonewright/unison", rev = "67c8961bb75da5ebd9e65475cace7fc6ba1afa9e" }
```

If you also use Contour, use the [same Git revision](docs/DEPENDENCIES.md) for all its crates.

## Match two rigs

Two names for the left thigh can map to the same target joint. Results follow the
source order, even when parents appear after their children.

```rust
use unison::{Bone, Matcher, Outcome, Reason, Skeleton, Twists};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = Skeleton::new(vec![Bone::named("左足"), Bone::named("足D.L")])?;
    let target = Skeleton::new(vec![Bone::named("thigh.R"), Bone::named("thigh.L")])?;
    let rows = Matcher::new(&target).correspond(&source, &[], Twists::Defer)?;
    assert_eq!(rows, vec![Outcome::Matched { target: 1, reason: Reason::Alias }; 2]);
    Ok(())
}
```

Target index 1 is `thigh.L`. Equally plausible targets stay ambiguous. Inspect the
candidates before passing a `Choice::Pair` or `Choice::Exclude` on the next call.

## Define your own bone names

[Naming profiles](docs/NAMING.md) let authors
define spellings, side markers and numbering for each rig. Copy
[default.toml](profiles/default.toml) or [override a few rules](docs/NAMING.md#start-from-the-default).
See the [Studio profile](profiles/studio.toml) for custom roles and the
[Rust example](examples/naming.rs) for matching and rename previews.
Enable the `toml` feature to load author-supplied profile text at runtime.
The bundled profiles and Rust builder work with the default features.

## Choose an operation

| Task | Start with | Example |
| --- | --- | --- |
| Preview a correspondence and resolve ties | `Matcher` | [Two consumers](examples/consumers.rs) |
| Separate free strands from body helpers | `chains::Chains` | [Weighted joints](docs/WORKFLOWS.md#inspect-weighted-strands) |
| Resolve imported groups and attachments | `intake::Intake` | [Intake](examples/intake.rs) |
| Transfer motion between rigs of different proportions | `pose::Plan` | [Arm reach](examples/pose.rs) |
| Hold several contacts on overlapping chains | `pose::ContactPlan` | [Simultaneous contacts](examples/contacts.rs) |

## Working with rigs

- Check [units, axes and ownership](docs/BOUNDARIES.md) before converting a rig.
- Follow the [matching and intake workflow](docs/WORKFLOWS.md) or inspect the [matching rules](docs/compatibility.md).
- For [pose retargeting](docs/pose.md), the **target** supplies motion and the **source** receives it.
- Run the [verification suite](CONTRIBUTING.md#verification) or the [synthetic Blender tests](docs/blender-test.md).
- Compare your results with the [downstream fixtures](docs/downstream.md) for the tagged release.

## Project

[Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security](SECURITY.md) ·
[License](LICENSE) · [Agent guide](CLAUDE.md)

[Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Releases](RELEASING.md) ·
[Dependencies](docs/DEPENDENCIES.md) · [Design decisions](DECISIONS.md) · [Source history](docs/PROVENANCE.md)
