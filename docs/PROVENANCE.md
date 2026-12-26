# Source history

Unison is distributed under [GPL-3.0-or-later](../LICENSE).

## Modification notice

On 2026-12-26 the Unison project adapted Overtone's joint naming,
matching, chain analysis, hierarchy repair and pose evaluation code.
The original code is copyright 2026 stringwright, GPL-3.0-or-later.
The adaptations preserve input indices, report ambiguous matches,
accept caller-supplied weight summaries and reuse compiled pose plans.
The source files retain their copyright and license notices.

The [legacy dictionary](../profiles/legacy.txt) retains the imported
alias rows and Unison's historical tool spellings. The default matcher
uses the original precedence with indexed lookup. The separate
[profile vocabulary](../profiles/humanoid.txt) reuses the humanoid
spellings and defines explicit conventions for opt-in analysis.
See [profile differences](NAMING.md#starting-points).

## Sources and comparisons

| Area | Source and comparison |
| --- | --- |
| Bone aliases, twists and joint matching | [Overtone naming rules](compatibility.md#provenance) |
| Weighted chains and branch selection | [Synthetic reference comparisons](compatibility.md#reference-checks) |
| Intake, hierarchy repair and reach | [Source modules](compatibility.md#provenance) and [intake checks](intake.md#synthetic-checks) |
| Rest alignment, pose evaluation and drivers | [Overtone pose comparison](pose.md#comparison-and-differences) |
| Shared numeric types | [Contour dependency](DEPENDENCIES.md) |

Keep the original copyright and SPDX notices when moving or adapting
code. Record the source revision, original path, license, intentional
differences and the synthetic case used for comparison in the relevant
guide. Keep original assets and host checkouts outside this repository.
