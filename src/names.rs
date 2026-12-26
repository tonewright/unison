// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool spellings adapted from Overtone f1d095b11, overtone-borrow/src/humanoid.rs.
//! Canonical spellings are protected locally so no host vocabulary is required.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

type Aliases = HashMap<&'static str, &'static str>;
type Markers = &'static [[&'static str; 2]];
type Rows = &'static [(&'static str, &'static [&'static str])];

struct Imports {
    prefixes: Markers,
    suffixes: Markers,
    import_prefixes: Markers,
    special_namespace: &'static str,
    deform_prefix: &'static str,
    twist: &'static str,
    local: &'static [&'static str],
    segments: &'static [&'static str],
    middle: Rows,
    sided: Rows,
    import_center: Rows,
    import_side: Rows,
    mix_center: Rows,
    mix_side: Rows,
}

const INPUT: Imports = include!(concat!(env!("OUT_DIR"), "/imports.rs"));

struct Dictionary {
    canonical: [HashSet<&'static str>; 2],
    aliases: [Aliases; 2],
    imports: [Aliases; 2],
    special: [Aliases; 2],
}
fn dictionary() -> &'static Dictionary {
    fn index(rows: Rows) -> Aliases {
        let mut aliases = Aliases::new();
        for &(word, names) in rows {
            for &name in names {
                assert!(
                    aliases.insert(name, word).is_none(),
                    "repeated legacy alias {name:?}"
                );
            }
        }
        aliases
    }
    static DATA: OnceLock<Dictionary> = OnceLock::new();
    DATA.get_or_init(|| {
        let ordinary = [INPUT.middle, INPUT.sided];
        Dictionary {
            canonical: ordinary.map(|rows| rows.iter().map(|row| row.0).collect()),
            aliases: ordinary.map(index),
            imports: [INPUT.import_center, INPUT.import_side].map(index),
            special: [INPUT.mix_center, INPUT.mix_side].map(index),
        }
    })
}

pub(crate) fn sided(name: &str) -> (&str, &'static str) {
    INPUT
        .prefixes
        .iter()
        .find_map(|&[prefix, side]| name.strip_prefix(prefix).map(|base| (base, side)))
        .or_else(|| {
            INPUT
                .suffixes
                .iter()
                .find_map(|&[suffix, side]| name.strip_suffix(suffix).map(|base| (base, side)))
        })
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
    let d = dictionary();
    let special = scope
        .rsplit(':')
        .next()?
        .eq_ignore_ascii_case(INPUT.special_namespace);
    let leaf = leaf.strip_prefix(INPUT.deform_prefix).unwrap_or(leaf);
    let (base, suffix) = sided(leaf);
    let lower = base.to_ascii_lowercase();
    let lookup = |stem: &str, side: usize| {
        if special && let Some(word) = d.special[side].get(stem) {
            return Some(*word);
        }
        d.imports[side].get(stem).copied()
    };
    let (stem, side) = if suffix.is_empty() {
        let Some(pair) = INPUT
            .import_prefixes
            .iter()
            .find_map(|&[prefix, side]| lower.strip_prefix(prefix).map(|stem| (stem, side)))
        else {
            return Some((lookup(&lower, 0)?, ""));
        };
        pair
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
        None if is_twist(base) => format!("{base}{side}"),
        None => name.to_owned(),
    }
}

// These labels carry local numbering. Identical numbers alone are insufficient.
pub(crate) fn chain(word: &str) -> bool {
    let leaf = word.rsplit(':').next().unwrap_or(word);
    let first = leaf
        .strip_prefix(INPUT.deform_prefix)
        .unwrap_or(leaf)
        .split([' ', '.'])
        .next()
        .unwrap_or_default();
    INPUT.local.iter().any(|s| first.eq_ignore_ascii_case(s))
}

pub(crate) fn is_twist(label: &str) -> bool {
    label.contains(INPUT.twist)
}

pub(crate) fn limb(word: &str) -> Option<String> {
    let (stem, side) = sided(word);
    let (base, _) = stem.split_once(INPUT.twist)?;
    Some(format!("{base}{side}"))
}

pub(crate) fn segment_base(word: &str) -> Option<&str> {
    let (base, digits) = word.rsplit_once(' ')?;
    (INPUT.segments.contains(&base)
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
