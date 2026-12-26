//! Small, editable humanoid conventions, each compiled once on first use.
//! These cover common spellings, not every exporter or control rig.
//! Clone a [CompiledProfile::definition] to customize a convention.

use super::{BoneRule, CompiledProfile, NamingProfile};
use std::sync::OnceLock;

fn humanoid(profile: NamingProfile, column: usize) -> NamingProfile {
    let mut profile = profile;
    for line in include_str!("../../profiles/humanoid.txt")
        .lines()
        .filter(|s| !s.starts_with('#'))
    {
        let mut cells = line.split('|');
        let role = cells.next().unwrap();
        let kind = cells.next().unwrap();
        let cell = cells.nth(column).unwrap();
        if cell.is_empty() {
            continue;
        }
        let mut names = cell.split(',');
        let mut rule = BoneRule::new(names.next().unwrap());
        rule.aliases = names.map(String::from).collect();
        rule.sided = kind.starts_with("sided");
        rule.twist_of = role.strip_suffix("_twist").map(String::from);
        let mut key = role.to_owned();
        if let Some((_, index)) = kind.split_once(':') {
            if index == "*" {
                rule.numbered = true;
            } else {
                rule.segment = Some(index.parse().unwrap());
                rule.role = Some(role.into());
                key = format!("{role}_{index}");
            }
        }
        assert!(profile.bones.insert(key, rule).is_none());
    }
    profile
}

/// Canonical Unison spellings such as `upper arm.L`.
pub fn unison() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        humanoid(NamingProfile::builder("unison"), 0)
            .compile()
            .unwrap()
    })
}

/// ASCII case-insensitive, dot-suffixed labels such as `UpperArm.L`.
pub fn generic() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let mut p = NamingProfile::builder("generic");
        p.ignore_ascii_case = Some(true);
        p.format.numbered = Some("{name}{index}.{side}".into());
        humanoid(p, 1).compile().unwrap()
    })
}

/// Namespaced Mixamo labels such as `mixamorig:LeftArm`.
pub fn mixamo() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let mut p = NamingProfile::builder("mixamo")
            .sides("Left", "Right")
            .sided_format("mixamorig:{side}{name}");
        p.format.center = Some("mixamorig:{name}".into());
        p.format.numbered = Some("mixamorig:{side}{name}{index}".into());
        humanoid(p, 2).compile().unwrap()
    })
}

/// Rigify deform labels. Reserve mechanism and original bones.
pub fn rigify() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let mut p = NamingProfile::builder("rigify").sided_format("DEF-{name}.{side}");
        p.format.center = Some("DEF-{name}".into());
        p.format.numbered = Some("DEF-{name}.{index:02}.{side}".into());
        p.protected_prefixes = vec!["MCH-".into(), "ORG-".into()];
        humanoid(p, 3).compile().unwrap()
    })
}

/// Japanese MMD labels with a zero-based thumb.
pub fn mmd() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let mut p = NamingProfile::builder("mmd")
            .sides("左", "右")
            .sided_format("{side}{name}");
        p.format.numbered = Some("{side}{name}{index}".into());
        let mut p = humanoid(p, 4);
        p.bones.get_mut("thumb").unwrap().offset = 1;
        p.compile().unwrap()
    })
}

/// Full literal comparison. No anatomy, chain or twist inference.
pub fn literal() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| NamingProfile::builder("literal").compile().unwrap())
}

/// Compatibility adapter for 0.1 normalization. Its definition describes
/// canonical outputs. The historical import grammar runs before lookup.
pub fn legacy() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let mut p = unison().definition().clone();
        p.name = "legacy".into();
        let mut profile = p.compile().unwrap();
        profile.legacy = true;
        profile
    })
}
