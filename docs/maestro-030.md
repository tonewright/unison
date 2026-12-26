# Matching evidence for Maestro 0.3.0

For the Maestro 0.3.0 handoff from `52d62dd`, update Unison and both
Contour dependencies together. Use the same Git URL and full revision
for every Contour dependency. Updating just one consumer leaves two
distinct `contour-math` packages even though both report version 0.1.0.

| Library | Verified Git revision |
| --- | --- |
| [Unison](https://github.com/tonewright/unison) | `e0bc5cab6787c321244c1404dfc51a58133d225b` |
| [Contour](https://github.com/tonewright/contour) math and skin | `bd59b3a6f84f0dcda20d31dd82c4e67c1fcaf96c` |

The [downstream check](../checks/maestro-030/Cargo.toml) pins the Unison
library commit on `codex/maestro-030-evidence` and the commit behind
Contour's public annotated `v0.1.0` tag. Both fetched from an empty
Cargo cache. Before distribution, retain a durable private ref for
Unison and repeat the check on authorized CI.

## Reproduce the downstream build

Use Rust 1.95 and an isolated runner with read access to private
Unison through its Git credential helper. Use a fresh Cargo home
and build directory. From the Unison repository root, run

```sh
export CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_TERMINAL_PROMPT=0
cd checks/maestro-030
cargo fetch --locked
cargo tree --locked --offline -i contour-math
cargo test --locked --offline
cargo run --locked --offline --bin consumers
```

Only the fetch needs network access. The tree should show a single
`contour-math` shared by the check and Unison. The
[integration tests](../checks/maestro-030/tests/shared_math.rs) verify
that Unison and the consumer share the same Rust type and that the
consumer can apply its transforms with `contour-skin`. Skin is a test
dependency of this separate workspace. Unison depends only on math.
This workspace compiles the repository's synthetic tests and example
against Git dependencies. Run `cargo test --locked --offline` at the
repository root to check those same fixtures against the working tree.
Neither command needs Blender or a Maestro checkout.

## Reading the fixtures

For weight transfer use `Matcher::new(&receiving_rig)` and
`correspond(&donor, choices, twists)`. All indices below are zero-based
within that snapshot. Row and unresolved `ancestor` indices refer to the
source. Matches and candidate lists refer to the target. An ancestor
offers context only. Candidates appear in ascending target index order
and have equal standing. Keep each source row even when several select
one target.

The [correspondence tests](../tests/correspondence.rs) assert typed
`Outcome` values. In `branch_evidence_narrows_ties_only_when_requested_and_supported`,
source parents follow their children. Source 0 (hand) connects through
2 (unknown) to 3 (forearm). Source 1 (digit) is a child of 0. The target
has separate forearm roots 4 and 5.

| Options | Source 0 | Source 1 | Source 2 | Source 3 |
| --- | --- | --- | --- | --- |
| Default | Alias [0, 1] | Exact [2, 3, 6] | NoCandidate, ancestor 3 | Exact 4 |
| With hierarchy | Hierarchy 0 | Hierarchy [2, 3] | NoCandidate, ancestor 3 | Exact 4 |
| With hierarchy and Exclude(2) | Alias [0, 1] | Exact [2, 3, 6] | Excluded | Exact 4 |
| With hierarchy and pair 3 to 5 | Hierarchy 1 | Hierarchy 6 | NoCandidate, ancestor 3 | Override 5 |
| With hierarchy and source 0 detached | Alias [0, 1] | Exact [2, 3, 6] | NoCandidate, ancestor 3 | Exact 4 |

Brackets mark ambiguity. Hierarchy narrows ordinary exact or alias ties
only when a matched ancestor supports a proper nonempty subset. An
excluded or ambiguous parent blocks that evidence. An unrelated target
branch leaves the tie intact.

In `unchanged_names_do_not_freeze_a_positional_twist_choice`, source 0
is a twist at X = 0.25 m. Source 1 always matches target 2 by `Exact`.
All heads lie on the X axis. Only target 1 moves, from 0.25 to 0.5 m.
The nearest policy uses a same-name radius of 0.03125 m.

| Evidence and choice | Outcome for source 0 |
| --- | --- |
| Nearest before the move | NearbyTwist 1 |
| Nearest after the move | NearestOnLimb 0 |
| Nearest with source head absent | MissingHead, ancestor 1 |
| Defer with source head absent | Twist, ancestor 1 |
| Limb with source head absent | Limb 2, shared with source 1 |
| Pair 0 to 1 with source head absent | Override 1 |

`ties_and_missing_evidence_never_choose_by_order` covers missing target
heads. `literal_beats_alias_but_equal_evidence_stays_ambiguous` checks
duplicate literal targets [1, 3]. `reordered_aliases_and_duplicate_source_rows_preserve_both_skeletons`
keeps both duplicate sources 3 and 4 matched to target 2 by `Exact`.

Maestro owns snapshot identities, rest-change detection, override
revalidation, group and weight policy, versioned preset codes and display.
Unison validates choice indices for the supplied snapshot. A valid index
alone cannot confirm that a saved choice still refers to the same bone.
Weight-transfer direction implies no pose direction.

## Optional evidence for one row

For 0.3.0, `rows.get(source)` gives constant-time borrowed access.
An ambiguous row already carries a reason and a candidate vector. A UI
can show its length and borrow the first `min(limit, len)` entries
without copying. No runner-up ranking or confidence score is retained.

If branch explanations become useful, a future query could compare the
default and hierarchy previews for the same inputs and choices. For one
source, return the original reason, final outcome by reference, count of
removed candidates and up to `limit` removed target indices. A linear
merge of the two ordered lists costs O(original + retained) time and
O(limit) output space per query, in addition to computing and retaining
both previews. This proposal adds no work to today's matcher.
