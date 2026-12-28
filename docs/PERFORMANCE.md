# Measuring Unison

Run `python scripts/verify.py --bench` after `cargo fetch --locked` to
check the library and run all five synthetic benchmarks. To repeat one,
replace `animation` in `cargo bench --locked --offline --bench animation`
with the target name from the table.

| Target | Workload | What to compare |
| --- | --- | --- |
| [preview](../benches/preview.rs) | Match labels and aliases | [Construction versus a reused index](compatibility.md#direct-preview-measurement) |
| [branches](../benches/branches.rs) | Compare forked strands | [Branch depth and ties](compatibility.md#branch-measurement) |
| [intake](../benches/intake.rs) | Resolve imported joints | [Lookup distribution and repeated calls](intake.md#positional-lookup-measurement) |
| [pose](../benches/pose.rs) | Evaluate a plan with limb corrections | [Setup and warm frames](pose.md#cost) |
| [animation](../benches/animation.rs) | Run long clips with and without contacts | [Median and tail latency](pose.md#animation-benchmark) |

## Cached matching

The [README timings](../README.md#performance) use the numbered-alias
fixture at [9017fef](https://github.com/tonewright/unison/commit/9017fef210900c6143c4c5ffd6da25bfd8c75da5).
The library and benchmark sources match v0.2.0. Each result is the median
of six runs on one logical processor of a Core i9-13900KF, with Rust
1.95.0 for `x86_64-pc-windows-msvc`. Each run reports the median of
seven batches. Run `cargo bench --locked --offline --bench preview`
to measure the same workloads locally.

The preview benchmark measures [profile](NAMING.md) analysis and
cached correspondence on 256, 512 and 4,096 numbered aliases. Setup includes
cloning the source. The repeated preview reuses both analyzed rigs and
the matcher. Each numbered alias must match its original target index
with the alias reason. Keep these separate from the historical exact-label
workload.

The matcher stores one target index and its original spelling directly
in the lookup table for a unique key. A second target promotes the entry
to a list in input order. Exact matches among duplicates retain their
original priority. A single winning spelling needs no candidate vector.

A separate mixed workload has one numbered knee helper, one face group
and two hair joints per four rows. Only the helper can match directly.
The benchmark checks the expected match indices and requires every row
to have a safe rename before timing repeated previews. Rename time includes
formatting, inverse checks, collision detection and ordering. The cached
preview skips three quarters of the rows by design. Compare like workloads.

## Compare changes

Record the commit, compiler, target, CPU and workload. Alternate baseline
and candidate runs on the same machine. Compare output correctness before
comparing timings. A change that drops tied candidates can look faster
while changing what the author sees.

Reuse the matcher and target analysis until the rig changes. Rebuild pose
plans when bindings or rest data change. Keep a workspace per stream.
Measure host evaluation, conversion, skinning and baking separately.
Hosted runner timings vary with load and have no pass threshold.
