# Roadmap

The [changelog](CHANGELOG.md) lists shipped features. These are candidates
for further work. Each needs a reproducible case before changing the API.

| Question | Evidence to collect |
| --- | --- |
| Would a caller benefit from seeing why a branch was rejected? | Try the [single-row evidence proposal](docs/maestro-030.md#optional-evidence-for-one-row) on ambiguous rigs. Measure the extra work and memory. |
| Which additional naming conventions are safe to recognize? | Supply synthetic labels for both sides, a conflicting literal and a case that must stay unresolved. Check [existing rules](docs/compatibility.md#direct-matcher-limits). |
| Where does matching slow down on dense rigs? | Compare equal-length forks and coincident heads with the [existing workloads](docs/PERFORMANCE.md). Preserve every tied candidate. |
| Which motion cases need better diagnostics? | Compare contact residuals and clamped reaches on changed proportions using the [pose tests](tests/pose.rs). |

File formats, preset storage, skinning, editing and simulation remain
with their [respective owners](docs/BOUNDARIES.md#ownership).
