// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool spellings adapted from Overtone f1d095b11, overtone-borrow/src/humanoid.rs.
//! Canonical spellings are protected locally so no host vocabulary is required.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

type Aliases = HashMap<&'static str, &'static str>;
#[derive(Default)]
struct Dictionary {
    canonical: [HashSet<&'static str>; 2],
    aliases: [Aliases; 2],
    imports: [Aliases; 2],
    mixamo: [Aliases; 2],
}
fn dictionary() -> &'static Dictionary {
    static DATA: OnceLock<Dictionary> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut d = Dictionary::default();
        for row in include_str!("../profiles/legacy.txt")
            .lines()
            .filter(|s| !s.starts_with('#'))
        {
            let mut cells = row.split('|');
            let group = cells.next().unwrap();
            let word = cells.next().unwrap();
            let side = usize::from(group.ends_with("side") || group == "sided");
            let index = match group {
                "middle" | "sided" => {
                    d.canonical[side].insert(word);
                    &mut d.aliases[side]
                }
                "import_center" | "import_side" => &mut d.imports[side],
                "mix_center" | "mix_side" => &mut d.mixamo[side],
                _ => unreachable!("unknown legacy group"),
            };
            for alias in cells {
                assert!(index.insert(alias, word).is_none());
            }
        }
        d
    })
}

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
    let lookup = |stem: &str, side: usize| {
        let d = dictionary();
        if mixamo && let Some(word) = d.mixamo[side].get(stem) {
            return Some(*word);
        }
        d.imports[side].get(stem).copied()
    };
    let (stem, side) = if suffix.is_empty() {
        if let Some(stem) = lower.strip_prefix("left") {
            (stem, ".L")
        } else if let Some(stem) = lower.strip_prefix("right") {
            (stem, ".R")
        } else {
            return Some((lookup(&lower, 0)?, ""));
        }
    } else {
        (lower.as_str(), suffix)
    };
    let stem = stem.trim_start_matches(['_', ' ']);
    Some((lookup(stem, 1)?, side))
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
    let d = dictionary();
    let index = usize::from(!side.is_empty());
    if d.canonical[index].contains(base) {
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
    match d.aliases[index].get(spelled.as_str()) {
        Some(word) => format!("{word}{side}"),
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
        for (index, side) in [(0, ""), (1, ".L"), (1, ".R")] {
            for (alias, canonical) in &dictionary().aliases[index] {
                let expected = format!("{canonical}{side}");
                assert_eq!(word(&expected), expected);
                let input = format!("{alias}{side}");
                assert_eq!(word(&input), expected, "{input}");
            }
        }
    }
}
