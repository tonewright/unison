<h1 align="center">Unison</h1>

<p align="center">Skeleton matching and pose retargeting in Rust.</p>

<p align="center">
  <a href="https://github.com/tonewright/unison/actions/workflows/check.yml"><img src="https://github.com/tonewright/unison/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Unison"></a>
  <img src="https://img.shields.io/badge/Rust-1.95%2B-d9c08a?labelColor=161920" alt="Rust 1.95 or later">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="docs/WORKFLOWS.md">Matching</a> ·
  <a href="docs/NAMING.md">Naming profiles</a> ·
  <a href="docs/pose.md">Retargeting</a> ·
  <a href="#performance">Performance</a>
</p>

Match joints across naming conventions, separate free strands from body helpers
and transfer motion between rigs with different proportions. Pass names, parents
and optional rest frames in memory. Your application reads the rig, reviews
ambiguous matches and applies the results.

## Match two rigs

Both target hands are named `hand.L`. Only one belongs to the matched forearm.
With hierarchy enabled, Unison selects **hand 1**. Both joints named `digit`
belong to that hand, so **2 and 3 stay tied**.

![Source forearm 0 matches target 0 by name. Source hand 1 matches target 1 by hierarchy, ruling out hand 5. Source digit 2 retains target candidates 2 and 3.](docs/matching.svg)

Results follow source order. Each match includes a reason. Several source joints
can share one target. Review ties and gaps, then pass `Choice::Pair` or
`Choice::Exclude` on the next call. [See the matching rules](docs/compatibility.md).

## Install

Use Rust 1.95 or later. Add the commit behind [v0.2.1](https://github.com/tonewright/unison/tree/v0.2.1)
to `Cargo.toml`. If you also use Contour, [pin its crates together](docs/DEPENDENCIES.md).

```toml
[dependencies]
unison = { git = "https://github.com/tonewright/unison", rev = "0ace3b32055ae99c1759d927e4dd3aeb5ec5b51e" }
```

<details>
<summary><strong>Try it in Rust</strong> · Match the two rigs above</summary>

Save this as `src/main.rs` and run `cargo run`. The assertions check all three
source rows, including the order of the tied candidates.

```rust
use unison::{Bone, Matcher, Outcome, Reason, Skeleton, Twists};

fn child(name: &str, parent: usize) -> Bone {
    Bone { parent: Some(parent), ..Bone::named(name) }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = Skeleton::new(vec![
        Bone::named("forearm.L"), child("hand.L", 0), child("digit", 1),
    ])?;
    let target = Skeleton::new(vec![
        Bone::named("forearm.L"), child("hand.L", 0),
        child("digit", 1), child("digit", 1),
        Bone::named("other"), child("hand.L", 4),
    ])?;

    let rows = Matcher::new(&target)
        .with_hierarchy()
        .correspond(&source, &[], Twists::Defer)?;

    assert_eq!(rows, vec![
        Outcome::Matched { target: 0, reason: Reason::Exact },
        Outcome::Matched { target: 1, reason: Reason::Hierarchy },
        Outcome::Ambiguous { candidates: vec![2, 3], reason: Reason::Exact },
    ]);
    Ok(())
}
```

</details>

## Work with a rig

| Task | Start with | Example |
| :--- | :--- | :--- |
| Review joint matches and overrides | `Matcher` | [Two consumers](examples/consumers.rs) |
| Define bone names and preview renames | `naming::NamingProfile` | [Custom conventions](examples/naming.rs) |
| Identify free strands using weights | `chains::Chains` | [Weighted joints](docs/WORKFLOWS.md#inspect-weighted-strands) |
| Resolve imported groups and attachments | `intake::Intake` | [Intake](examples/intake.rs) |
| Transfer motion and correct limb reach | `pose::Plan` | [Arm reach](examples/pose.rs) |
| Hold contacts on overlapping chains | `pose::ContactPlan` | [Two hands](examples/contacts.rs) |

**Naming.** Extend [default.toml](profiles/default.toml) or use the
[Studio profile](profiles/studio.toml) as a template. The bundled
profiles and Rust builder work with default features. [Enable `toml`](docs/NAMING.md#start-from-the-default)
to parse author-supplied profiles at runtime.

**Coordinates.** Supply absolute rest frames in metres, with +Z up, +X toward
the subject’s left and −Y forward. Leave missing positions absent.
[Check the coordinate and index conventions](docs/BOUNDARIES.md).

**Motion.** The target supplies motion and the source receives it.
Build a plan once and reuse a workspace for [each frame](docs/pose.md#each-animation-frame).
The [Blender tests](docs/blender-test.md) exercise this workflow on synthetic rigs.

## Performance

Reuse both analyzed rigs and the matcher for repeated previews. These median
times measure one cached call on synthetic rigs with numbered aliases.

| Joints per rig | 256 | 512 | 4,096 |
| :--- | ---: | ---: | ---: |
| Cached match | 9.41 µs | 19.10 µs | 161.53 µs |

Measured with the v0.2.0 code on one Core i9-13900KF thread using Rust 1.95.0 on Windows.
[See the benchmark method and other workloads](docs/PERFORMANCE.md).

## Project

[Contributing](CONTRIBUTING.md) · [Code of conduct](https://github.com/tonewright/.github/blob/main/CODE_OF_CONDUCT.md) · [Security](SECURITY.md) ·
[License](LICENSE) · [Agent guide](AGENTS.md)

[Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Releases](RELEASING.md) ·
[Downstream checks](docs/downstream.md) · [Decisions](DECISIONS.md) · [Source history](docs/PROVENANCE.md)
