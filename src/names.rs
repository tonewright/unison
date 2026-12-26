// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool spellings adapted from Overtone f1d095b11, overtone-borrow/src/humanoid.rs.
//! Canonical spellings are protected locally so no host vocabulary is required.

struct Row {
    word: &'static str,
    names: &'static [&'static str],
}

const fn row(word: &'static str, names: &'static [&'static str]) -> Row {
    Row { word, names }
}

const MIDDLE: [Row; 6] = [
    row("hips", &["下半身", "lowerbody"]),
    row("spine 1", &["上半身", "upperbody"]),
    row("spine 2", &["上半身2", "upperbody2"]),
    row("chest", &["上半身3", "upperbody3"]),
    row("neck", &["首", "neck"]),
    row("head", &["頭", "head"]),
];

const SIDED: [Row; 31] = [
    row("clavicle", &["肩", "shoulder"]),
    row("upper arm", &["腕", "arm"]),
    row("forearm", &["ひじ", "elbow"]),
    row("hand", &["手首", "wrist"]),
    row("upper arm twist 1", &["腕捩1", "armtwist1"]),
    row("upper arm twist 2", &["腕捩2", "armtwist2"]),
    row("upper arm twist 3", &["腕捩3", "armtwist3"]),
    row("upper arm twist 4", &["腕捩", "armtwist"]),
    row("forearm twist 1", &["手捩1", "handtwist1"]),
    row("forearm twist 2", &["手捩2", "handtwist2"]),
    row("forearm twist 3", &["手捩3", "handtwist3"]),
    row("forearm twist 4", &["手捩", "handtwist"]),
    row("thigh", &["足", "足d", "leg", "legd"]),
    row("calf", &["ひざ", "ひざd", "knee", "kneed"]),
    row("foot", &["足首", "足首d", "ankle", "ankled"]),
    row(
        "toe",
        &[
            "足先ex",
            "足先",
            "つま先",
            "toe",
            "toetip",
            "legtip",
            "legtipex",
        ],
    ),
    row("thumb 1", &["親指0", "thumb0"]),
    row("thumb 2", &["親指1", "thumb1"]),
    row("thumb 3", &["親指2", "thumb2"]),
    row("index 1", &["人指1", "人差指1", "indexfinger1"]),
    row("index 2", &["人指2", "人差指2", "indexfinger2"]),
    row("index 3", &["人指3", "人差指3", "indexfinger3"]),
    row("middle 1", &["中指1", "middlefinger1"]),
    row("middle 2", &["中指2", "middlefinger2"]),
    row("middle 3", &["中指3", "middlefinger3"]),
    row("ring 1", &["薬指1", "ringfinger1"]),
    row("ring 2", &["薬指2", "ringfinger2"]),
    row("ring 3", &["薬指3", "ringfinger3"]),
    row("pinky 1", &["小指1", "littlefinger1"]),
    row("pinky 2", &["小指2", "littlefinger2"]),
    row("pinky 3", &["小指3", "littlefinger3"]),
];

pub(crate) fn sided(name: &str) -> (&str, &'static str) {
    let ending = |suffix: &str, side| name.strip_suffix(suffix).map(|base| (base, side));
    let by_end = [
        (".L", ".L"),
        ("_L", ".L"),
        (".l", ".L"),
        ("_l", ".L"),
        (".R", ".R"),
        ("_R", ".R"),
        (".r", ".R"),
        ("_r", ".R"),
    ];
    name.strip_prefix('左')
        .map(|base| (base, ".L"))
        .or(name.strip_prefix('右').map(|base| (base, ".R")))
        .or(by_end
            .into_iter()
            .find_map(|(suffix, side)| ending(suffix, side)))
        .unwrap_or((name, ""))
}

fn narrow(c: char) -> char {
    match c {
        '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
        _ => c.to_ascii_lowercase(),
    }
}

// Import only known anatomical spellings. Unknown helpers retain their
// namespace, numeric suffixes and original case for literal comparison.
fn imported(name: &str) -> Option<(&'static str, &'static str)> {
    let (scope, leaf) = name.rsplit_once(':').unwrap_or(("", name));
    let mixamo = scope.rsplit(':').next()?.eq_ignore_ascii_case("mixamorig");
    let leaf = leaf.strip_prefix("DEF-").unwrap_or(leaf);
    let (base, suffix) = sided(leaf);
    let lower = base.to_ascii_lowercase();
    let (stem, side) = if suffix.is_empty() {
        if let Some(stem) = lower.strip_prefix("left") {
            (stem, ".L")
        } else if let Some(stem) = lower.strip_prefix("right") {
            (stem, ".R")
        } else {
            return Some((
                match lower.as_str() {
                    "hips" | "pelvis" => "hips",
                    "spine" if mixamo => "spine 1",
                    "spine1" if mixamo => "spine 2",
                    "spine2" if mixamo => "chest",
                    "neck" => "neck",
                    "head" => "head",
                    "chest" => "chest",
                    _ => return None,
                },
                "",
            ));
        }
    } else {
        (lower.as_str(), suffix)
    };
    let stem = stem.trim_start_matches(['_', ' ']);
    let word = match stem {
        "shoulder" | "clavicle" => "clavicle",
        "arm" | "upperarm" | "upper_arm" | "upper arm" => "upper arm",
        "forearm" | "lowerarm" | "lower_arm" | "lower arm" => "forearm",
        "hand" | "wrist" => "hand",
        "upleg" | "upperleg" | "upper_leg" | "thigh" => "thigh",
        "leg" if mixamo => "calf",
        "lowerleg" | "lower_leg" | "calf" | "shin" => "calf",
        "foot" | "ankle" => "foot",
        "toebase" | "toe" => "toe",
        _ => return None,
    };
    Some((word, side))
}

/// Read side evidence without allocating a canonical label on each
/// positional query. Explicit prefixes and suffixes already give the side.
pub(crate) fn side(name: &str) -> &'static str {
    let (_, side) = sided(name);
    if side.is_empty() {
        imported(name).map_or("", |(_, side)| side)
    } else {
        side
    }
}

/// Read either side of a correspondence. Protect "thumb 1.L" from the
/// zero-based tool spelling "thumb1.L" before removing spaces.
pub(crate) fn word(name: &str) -> String {
    let (base, side) = sided(name);
    let rows: &[Row] = if side.is_empty() { &MIDDLE } else { &SIDED };
    if rows.iter().any(|r| r.word == base) {
        return format!("{base}{side}");
    }
    if let Some((word, side)) = imported(name) {
        return format!("{word}{side}");
    }
    let spelled: String = base
        .chars()
        .filter(|c| !matches!(c, ' ' | '_'))
        .map(narrow)
        .collect();
    match rows
        .iter()
        .find(|row| row.names.contains(&spelled.as_str()))
    {
        Some(row) => format!("{}{side}", row.word),
        // Use the same side spelling for both the twist and its limb, even
        // for numbers and limbs outside the tool alias rows.
        None if base.contains(" twist ") => format!("{base}{side}"),
        None => name.to_owned(),
    }
}

// These labels carry local numbering. Identical numbers alone are insufficient.
pub(crate) fn chain(word: &str) -> bool {
    let leaf = word.rsplit(':').next().unwrap_or(word);
    let first = leaf
        .strip_prefix("DEF-")
        .unwrap_or(leaf)
        .split([' ', '.'])
        .next()
        .unwrap_or_default();
    ["hair", "skirt", "cloth", "face"]
        .iter()
        .any(|s| first.eq_ignore_ascii_case(s))
}

pub(crate) fn limb(word: &str) -> Option<String> {
    let (stem, side) = sided(word);
    let (base, _) = stem.split_once(" twist ")?;
    Some(format!("{base}{side}"))
}

pub(crate) fn segment_base(word: &str) -> Option<&str> {
    let (base, digits) = word.rsplit_once(' ')?;
    (matches!(base, "neck" | "spine")
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit()))
    .then_some(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_spellings_round_trip_through_canonical_names() {
        for (rows, side) in [(&MIDDLE[..], ""), (&SIDED[..], ".L"), (&SIDED[..], ".R")] {
            for row in rows {
                let expected = format!("{}{side}", row.word);
                assert_eq!(word(&expected), expected);
                for alias in row.names {
                    let input = format!("{alias}{side}");
                    assert_eq!(word(&input), expected, "{input}");
                }
            }
        }
    }
}
