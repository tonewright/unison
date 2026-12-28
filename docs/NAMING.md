# Bone naming profiles

Naming profiles are available from Unison v0.2.0. Existing callers can
keep using plain skeletons with the [original matcher](compatibility.md#direct-matcher-limits).

## Start from the default

[default.toml](../profiles/default.toml) defines the Unison convention.
Copy it to change the full vocabulary or extend it to change a few rules.
Hosts can offer its source as a template with `profiles::DEFAULT_TOML`.
The compiled profile is available as `profiles::default()` and `profiles::unison()`.
Both return the same immutable index.

A project can change just the upper arm in a short file.

```toml
version = 1
name = "Project"
extends = "unison"

[bones.upper_arm]
name = "Bicep"
aliases = ["Arm"]
```

Enable Unison’s `toml` feature to read author profiles. This example lets
the application opt in with its own Cargo feature.

```toml
[features]
toml = ["unison/toml"]
```

Build with `cargo build --features toml`. Read the file into a string in
the application and pass the text to `load_project`. Supply the base
definition explicitly so the same project file resolves the same way.

```rust
#[cfg(feature = "toml")]
fn load_project(
    text: &str,
) -> Result<unison::naming::CompiledProfile, Box<dyn std::error::Error>> {
    use unison::naming::{NamingProfile, profiles};
    let project = NamingProfile::from_toml(text)?;
    let parent = profiles::default().definition();
    Ok(project.compile_with(std::slice::from_ref(parent))?)
}
```

The example accepts `Bicep.L` and `Arm.L`, emits `Bicep.L` and keeps the
parent's other rules. Load the selected profile once per project revision.
A full copy can use `compile()` directly. Editing a project file requires
reloading that file and analyzing the rigs again. The bundled copy changes
when Unison is rebuilt. The library never searches the filesystem.

## Choose a convention for each rig

A role identifies the same joint across profiles. For example, `upper_arm`
on the subject's left can be `mixamorig:LeftArm`, `DEF-upper_arm.L` or
`BN_L_ArmUpper`. Use any shared role key for a wing, tail or mechanical part.
Keep distinct meanings in distinct roles even if some tools use the same label.

```rust
use unison::{Bone, Matcher, Skeleton, Twists, naming::{NamingProfile, profiles}};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let studio = NamingProfile::builder("Studio")
        .sides("L", "R")
        .sided_format("BN_{side}_{name}")
        .bone("upper_arm", "UpperArm")
        .alias("upper_arm", "ArmUpper")
        .compile()?;

    let source = Skeleton::new(vec![Bone::named("BN_L_ArmUpper")])?;
    let target = Skeleton::new(vec![Bone::named("DEF-upper_arm.L")])?;
    let a = studio.analyze(&source);
    let b = profiles::rigify().analyze(&target);
    let matcher = Matcher::from_named(&b);
    let rows = matcher.correspond_named(&a, &[], Twists::Defer)?;
    assert_eq!(rows[0].structural_target(), Some(0));

    let meaning = a.rows()[0].resolution.unique().unwrap();
    assert_eq!(profiles::mixamo().format(meaning)?, "mixamorig:LeftArm");
    assert_eq!(a.bones()[0].name.as_deref(), Some("BN_L_ArmUpper"));
    Ok(())
}
```

Analyze **both** rigs. A plain skeleton uses a separate historical name
index. Mixing a plain and an analyzed rig produces no automatic direct
name matches. Use `profiles::legacy()` on the side that needs historical
alias recognition. Use `profiles::literal()` on both for exact labels alone.

### Compatibility checks

These are single-row [fixtures](../tests/profile_safety.rs) with no manual
choices and `Twists::Defer`. Both sides use the same mode. Exact literal
mode matches each identical nonblank label in these examples.

| Source → target | Plain skeletons | Default and legacy profiles |
| --- | --- | --- |
| `hair 3.2.L` → same | Chain gap | Chain gap, address available |
| `face 1.1` → same | Chain gap | No candidate, review local group |
| `thigh twist 1.L` → same | Twist gap | Twist gap |
| `knee back.L` → same | Exact | Exact, placement available |
| `pelvis` → `hips` | Alias | No candidate |
| `neck 2` → `neck` | Segment | No candidate |

When adopting profiles, analyze both skeletons before matching. Rebuild
the cached analysis whenever a rig or convention changes.

## Starting points

| Function in `unison::naming::profiles` | Example | Scope |
| --- | --- | --- |
| [`unison()`](../profiles/default.toml) | `upper arm.L` | Canonical humanoid spellings |
| [`studio()`](../profiles/studio.toml) | `BN_L_Lock_03_C12` | Example with helpers and joint-first chain numbering |
| [`generic()`](../profiles/generic.toml) | `UpperArm.L` | ASCII case-insensitive, dot-separated sides |
| [`mixamo()`](../profiles/mixamo.toml) | `mixamorig:LeftArm` | Explicit namespace, English side prefix |
| [`rigify()`](../profiles/rigify.toml) | `DEF-upper_arm.L` | Selected deform bones, reserves `MCH-` and `ORG-` |
| [`mmd()`](../profiles/mmd.toml) | `左腕`, `右親指0` | Selected Japanese stems with ASCII indices and a zero-based thumb |
| [`literal()`](../profiles/literal.toml) | Any nonblank label | No role inference, side parsing or local chain guard |
| `legacy()` | `avatar:mixamorig:LeftArm` | Historical normalization followed by the Unison dictionary |

Each linked file lists its own stems, aliases and formats. These starting
points cannot establish the anatomy of every rig.
For example, Rigify spine numbering varies with spine subdivisions.
Inspect the actual labels and rest skeleton. Adjust a clone of
`profile.definition()` before compiling it. The legacy adapter's extra
normalization is specific to that adapter. Its definition contains the
output vocabulary only. Plain skeletons retain the full historical
fallbacks for numbered necks, spines and arbitrary twist labels.
The [compatibility import table](../profiles/compatibility/imports.toml)
has a separate internal schema for historical aliases and precedence.
Use the default profile above for editing.

To compare conventions, pass a skeleton, a slice of profile references
and a minimum number of recognized labels to `naming::detect`. Scores
count distinct nonblank input strings once each. The report lists
unique hits, ambiguous labels, protected labels and unknowns. Ties at
the top, zero hits and insufficient evidence yield no suggestion.
The application decides whether to use the suggestion.

## Author a profile

The [Studio TOML example](../profiles/studio.toml) includes a custom wing,
twist and hair strand. Enable the optional `toml` Cargo feature to decode
text with `NamingProfile::from_toml(text)?`. Then call `compile()?`.
The host supplies the text and owns storage, resource limits and selection.
The Rust builder works with the default features. A standalone definition
inherits omitted side markers, formats and case policy from the default.
It starts with an empty vocabulary and no reservations. Use `extends` to
inherit bone rules and reservations.

- Set `version = 1` and a nonblank `name`. Unknown TOML fields fail decoding.
- Set `extends` to a parent name and use `child.compile_with(&parents)?`.
  Pass the parent definitions explicitly, including any ancestors.
  Missing names, repeated registrations and cycles are errors.
  A child replaces a whole bone rule by key. Formats inherit field by
  field. Side markers inherit as a pair. Reservations accumulate.
- `[side]` sets distinct `left` and `right` markers. The defaults are
  `L` and `R`. `ignore_ascii_case = true` folds ASCII during lookup.
  Other characters compare exactly. Unknown labels preserve case.
- `protected` lists whole labels. `protected_prefixes` lists literal
  prefixes. Both take precedence over matching rules.
- `review_prefixes` reserves a label only when no rule recognizes it.
  The default uses these guards to prevent literal matching of malformed
  or underspecified chain and twist labels. Its four limb twist prefixes
  include forms missing the number or side. A manual pair is still valid.
- `[bones.KEY]` defines a `BoneRule`. Keys and roles use ASCII letters,
  digits and underscores. Stems, aliases and side markers support Unicode.
  The preferred `name` is used for output. `aliases` are input stems.
  `sided` defaults to true. Use false for central or unsided joints.

### Templates and indices

| Field under `[format]` | Default |
| --- | --- |
| `center` | `{name}` |
| `sided` | `{name}.{side}` |
| `center_numbered` | `{name} {index}` |
| `numbered` | `{name} {index}.{side}` |

Set a rule's `pattern` to override its default. Each applicable field
appears exactly once. All other text, including namespaces, is literal.
Templates match the whole label. There are no wildcard or script hooks.

Use `numbered = true` for a variable index. `{index}` accepts decimal
ASCII numbers without redundant zeros. `{index:02}` uses a minimum width
of two digits. Widths range from 1 to 10. Separate indices from adjacent
literal digits. The semantic segment is the written number plus `offset`.
Use `offset = 1` for zero-based input. Written numbers must fit `u32`
and semantic segments must be in `1..=u32::MAX`.

To handle an irregular fixed spelling, use a separate key with `role`
and `segment`, such as `role = "spine"`, `segment = 2`, `sided = false`
and `name = "Spine1"`. Fixed outputs precede variable numbering.
The formatter checks every generated name by parsing it back. It reports
unsupported roles or sides, invalid segments and conflicting spellings.

### Two numbers on a local chain

Use `[chains.FAMILY]` to preserve both the chain and the joint number.

```toml
[chains.hair]
name = "Hair"
pattern = "{name}_{chain:02}_{index:02}.{side}"
unsided = "{name}_{chain:02}_{index:02}"
kind = "hair"
```

Each template requires `{name}`, `{chain}` and `{index}` once each.
Separate the two positive decimal numbers with literal text. Either order
works. Include `{side}` for sided output. Add `unsided` to also support
joints without a side. Both numbers use the same padding rules as segments.
A family key must be distinct from all ordinary roles.

`profile.analyze_label("hair 3.2.L").address()` on the default convention
returns the hair family, left side, chain 3 and joint 2. Pass the address to
`format_local` for translation. The profile above emits `Hair_03_02.L`.
`NameResolution` alone identifies the family and side. The two numbers
remain on each evidence row, including when multiple rules compete.
The ordinary formatter refuses to guess missing numbers.

A local number identifies a location on one rig. Direct matching and
duplicate folding skip these rows. Set `kind` to `hair`, `skirt` or
`cloth` to classify unknown joints for weighted analysis. Omit it for
review-only groups like the default face family. They can be renamed,
but automatic matching, position and ancestor fallbacks stay disabled.
Explicit pairs and exclusions take precedence. Declare `review_prefixes`
to catch malformed spellings that fall outside the numeric grammar.

### Joint helpers and separate segments

Use `[helpers]` for joint keys and display stems. Under `[helper_format]`
declare any of `front`, `mid`, `back` and `numbered`. Each placement applies
to every declared joint on both sides. Only numbered helpers take an index.

```toml
[helpers]
knee = "Hinge"

[helper_format]
front = "{side}_{name}_A"
numbered = "{side}_{name}_{index:02}"
```

With L/R markers, `L_Hinge_A` corresponds to `knee front.L`.
Use `BoneIdentity::helper()` for the joint, side and placement.
The internal role encoding is opaque. Helper names establish no skin
weights or rotation shares. Supply that evidence independently.

Helpers require a direct match or a manual choice. The top-level
`direct_only` list extends this policy to ordinary bone declaration keys.
In the default convention `pelvis` and `hips` can coexist, as can `neck 2`
and `neck`. A missing counterpart stays unresolved even when a nearby
ancestor could have filled the gap. To collapse a segment, pair it explicitly.
The legacy profile honors canonical fixed spellings before import aliases.
When its historical chain guard recognizes a scoped label such as
`asset:DEF-face 1.2` but the profile cannot recover a family, the row
requires review. It cannot inherit a match or be paired by proximity.
Use an explicit project template to interpret that spelling.
Plain skeletons keep the original pelvis alias and neck segment fallback.

Inspect `NameRow::review` alongside the original bone. It distinguishes
reserved controls, unsupported forms, competing meanings and review-only
local groups. For example, an unsided numbered arm twist requires review.
No side is guessed. These reasons describe automatic matching restrictions.
A uniquely recognized face group still has a reversible label.

### Twist, chain and pose semantics

`twist_of` refers to an unnumbered limb role on the same side.
Two profiled twists qualify for the same-name radius only when their
identities and declared limbs agree. Otherwise nearest matching considers
the source limb and its twists on the target. An ordinary role cannot claim
a twist by reusing its key. Explicit pairs remain available.
`Twists::Defer`, `Limb` and `Nearest` retain their existing policies.
Declare `chain = "hair"`, `"skirt"` or `"cloth"` for locally numbered
strands. These labels skip direct matching. Chain hints fill unknown
roles. Caller-supplied body regions and strand kinds take precedence.
Supply weight evidence as in the [intake guide](intake.md). Protected
and ambiguous names are boundaries. Supply zero shared mass at a boundary
and until a new body anchor, or use `Prepared::evidence`.

Local families and twist rules cannot supply anatomical landmarks even
if the author gives a family a key such as `foot`.
Use the role keys in the shared dictionary for existing humanoid pose
operations. Arbitrary roles support matching and renaming. They do not
create new IK solvers. Explicit bindings are still available.

## Inspect decisions and preview edits

1. Inspect `NamedSkeleton::rows` alongside original `bones()`. Each row
   has the resolution and matching declaration keys and alias indices.
   `parse` returns just the resolution. `explain` also returns evidence.
2. Multiple spellings for one identity agree. Multiple identities for
   one label stay ambiguous, even if the other rig supports only one.
   Reserved and ambiguous inputs yield `Gap::NoCandidate` in the existing
   matcher. Inspect the naming row for the cause. Neither can receive
   automatic intake fallbacks. Explicit pairs and exclusions still win.
3. For recognized labels, match equal roles, sides and segments. An exact
   original spelling wins among otherwise equivalent ordinary candidates.
   Unknowns match only other identical unknowns by name. Duplicate targets
   preserve their indices. Hierarchy narrowing remains optional. Weighted
   intake can separately use positional evidence for eligible unresolved rows.
4. For a single row, `profiles::studio().translate(&row)` preserves
   local numbers and checks that strand kind and twist limb agree. A
   conflicting hint gives `RenameIssue::Format(FormatError::Conflict)`.
   Unsupported source forms give `RenameIssue::UnsupportedForm`.
   Use `RenamePlan::from_named` for a cached analysis or `RenamePlan::build`
   for a one-off preview. `rows` retain originals, proposals and blocking
   issues. `order` lists safe changes with dependencies first. Cycles,
   duplicate proposals, occupied destinations and their dependents stay
   out of that order. Additional host reservations use original indices.
   The planner compares exact labels within this skeleton. Check host
   constraints such as case folding, length limits and external references
   before applying changes. Unison never edits the scene.

Run `cargo run --example naming` for the [complete preview](../examples/naming.rs).
See [profile fixtures](../tests/naming.rs), [rig integration](../tests/named_rigs.rs)
and [rename dependencies](../tests/rename.rs).

## Reuse and cost

Compile once per definition. Exact spellings use a hash index. Numbered
patterns share a prefix tree with suffix lookups at digit boundaries.
Reserved prefixes use the same tree. Parsing retains all hits and sorts
them for stable evidence. Detection parses each distinct label once per
profile. Rename dependency walks are iterative and take expected linear
time in rows and label bytes after formatting.

`analyze` clones the skeleton once. `analyze_owned` takes ownership of it.
Reuse the resulting snapshot and target index across previews. Rest edits
and hierarchy preparation preserve the cached evidence. Reanalyze after
renaming, reordering or changing a profile. No profile parsing occurs in
pose evaluation. Run `cargo bench --bench preview` to time source analysis
and repeated matching separately.
