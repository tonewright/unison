use super::{CompiledProfile, ProfileError};
use crate::chains::Kind;
use std::collections::{BTreeMap, HashSet};

/// Literal side markers. Defaults to L and R.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "toml",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Sides {
    /// Left marker.
    pub left: String,
    /// Right marker.
    pub right: String,
}

/// Each field inherits independently. All patterns require exactly one
/// `{name}`. Sided patterns require `{side}`. Numbered patterns require
/// `{index}` or a minimum width, such as `{index:02}`.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "toml",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Formats {
    /// Default `{name}`.
    pub center: Option<String>,
    /// Default `{name}.{side}`.
    pub sided: Option<String>,
    /// Default `{name} {index}.{side}`.
    pub numbered: Option<String>,
    /// Default `{name} {index}`.
    pub center_numbered: Option<String>,
}

fn yes() -> bool {
    true
}

/// One spelling and its input aliases. Use [BoneRule::new] for sided bones.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "toml",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct BoneRule {
    /// Preferred stem.
    pub name: String,
    /// Alternate stems accepted on input.
    #[cfg_attr(feature = "toml", serde(default))]
    pub aliases: Vec<String>,
    /// Generate both sides. Defaults to true.
    #[cfg_attr(feature = "toml", serde(default = "yes"))]
    pub sided: bool,
    /// Include a variable segment number.
    #[cfg_attr(feature = "toml", serde(default))]
    pub numbered: bool,
    /// Add to the written number to get the semantic segment.
    #[cfg_attr(feature = "toml", serde(default))]
    pub offset: i32,
    /// Fixed semantic segment for an irregular spelling.
    pub segment: Option<u32>,
    /// Override the role key for irregular spellings.
    pub role: Option<String>,
    /// Override the default format for this rule.
    pub pattern: Option<String>,
    /// Role of the unnumbered limb for twist handling.
    pub twist_of: Option<String>,
    /// Local strand numbers carry no direct correspondence.
    pub chain: Option<Kind>,
}

impl BoneRule {
    /// Sided and unnumbered, with no aliases.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            aliases: vec![],
            sided: yes(),
            numbered: false,
            offset: 0,
            segment: None,
            role: None,
            pattern: None,
            twist_of: None,
            chain: None,
        }
    }
}

/// Local chain family. Supply one pattern with both numeric fields.
/// Omit the strand kind for a review-only family such as face groups.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "toml",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct ChainRule {
    /// Literal family stem.
    pub name: String,
    /// Template with `{name}`, `{chain}`, `{index}` and optionally `{side}`.
    pub pattern: String,
    /// Additional unsided template when the primary pattern has a side.
    pub unsided: Option<String>,
    /// Optional hint for structural strand analysis.
    pub kind: Option<Kind>,
}

/// Editable profile definition. Build in memory, or enable `toml` to read
/// the same structure from text supplied by your application.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "toml",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct NamingProfile {
    /// Schema version. Currently 1.
    pub version: u32,
    /// Nonblank identifier used by inheritance and detection.
    pub name: String,
    /// Parent identifier, resolved only from caller-supplied definitions.
    pub extends: Option<String>,
    /// Optional side marker pair.
    pub side: Option<Sides>,
    /// Literal templates.
    #[cfg_attr(feature = "toml", serde(default))]
    pub format: Formats,
    /// Fold ASCII case for lookup. Defaults to false.
    pub ignore_ascii_case: Option<bool>,
    /// Reserved full labels.
    #[cfg_attr(feature = "toml", serde(default))]
    pub protected: Vec<String>,
    /// Reserved literal prefixes.
    #[cfg_attr(feature = "toml", serde(default))]
    pub protected_prefixes: Vec<String>,
    /// Unrecognized labels starting with these prefixes are reserved for review.
    #[cfg_attr(feature = "toml", serde(default))]
    pub review_prefixes: Vec<String>,
    /// Ordinary rule keys that must never fall back to proximity or inheritance.
    #[cfg_attr(feature = "toml", serde(default))]
    pub direct_only: Vec<String>,
    /// Joint key to display stem for joint helpers.
    #[cfg_attr(feature = "toml", serde(default))]
    pub helpers: BTreeMap<String, String>,
    /// Helper placement templates, keyed by front, mid, back or numbered.
    #[cfg_attr(feature = "toml", serde(default))]
    pub helper_format: BTreeMap<String, String>,
    /// Named rules. Child entries replace entire parent entries by key.
    #[cfg_attr(feature = "toml", serde(default))]
    pub bones: BTreeMap<String, BoneRule>,
    /// Two-number local address rules, keyed by shared family.
    #[cfg_attr(feature = "toml", serde(default))]
    pub chains: BTreeMap<String, ChainRule>,
}

impl NamingProfile {
    /// Start a case-sensitive convention with no rules.
    pub fn builder(name: impl Into<String>) -> Self {
        Self {
            version: 1,
            name: name.into(),
            extends: None,
            side: None,
            format: Formats::default(),
            ignore_ascii_case: None,
            protected: vec![],
            protected_prefixes: vec![],
            review_prefixes: vec![],
            direct_only: vec![],
            helpers: BTreeMap::new(),
            helper_format: BTreeMap::new(),
            bones: BTreeMap::new(),
            chains: BTreeMap::new(),
        }
    }
    /// Decode versioned TOML. Call [Self::compile_with] to resolve inheritance and validate rules.
    #[cfg(feature = "toml")]
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
    /// Set literal side markers.
    pub fn sides(mut self, left: &str, right: &str) -> Self {
        self.side = Some(Sides {
            left: left.into(),
            right: right.into(),
        });
        self
    }
    /// Set the unnumbered sided template.
    pub fn sided_format(mut self, pattern: &str) -> Self {
        self.format.sided = Some(pattern.into());
        self
    }
    /// Add or replace a sided bone.
    pub fn bone(self, role: &str, name: &str) -> Self {
        self.rule(role, BoneRule::new(name))
    }
    /// Add or replace a rule.
    pub fn rule(mut self, key: &str, rule: BoneRule) -> Self {
        self.bones.insert(key.into(), rule);
        self
    }
    /// Append a spelling to a local rule. Compilation rejects undeclared roles.
    pub fn alias(mut self, key: &str, name: &str) -> Self {
        self.bones
            .entry(key.into())
            .or_insert_with(|| BoneRule::new(""))
            .aliases
            .push(name.into());
        self
    }
    /// Validate and index a standalone definition.
    pub fn compile(&self) -> Result<CompiledProfile, ProfileError> {
        self.compile_with(&[])
    }
    /// Resolve the single parent chain iteratively. Missing, duplicate or cyclic
    /// definitions fail before creating an index. No ambient registry is consulted.
    pub fn compile_with(&self, parents: &[Self]) -> Result<CompiledProfile, ProfileError> {
        let mut registry = BTreeMap::from([(&self.name, self)]);
        for p in parents {
            if registry.insert(&p.name, p).is_some() {
                return Err(ProfileError::Duplicate(p.name.clone()));
            }
        }
        let mut visited = HashSet::new();
        let mut stack = vec![];
        let mut p = self;
        loop {
            if !visited.insert(&p.name) {
                return Err(ProfileError::Cycle(p.name.clone()));
            }
            if p.version != 1 || p.name.trim().is_empty() {
                return Err(ProfileError::InvalidProfile(p.name.clone()));
            }
            stack.push(p);
            let Some(name) = &p.extends else { break };
            p = registry
                .get(name)
                .ok_or_else(|| ProfileError::Missing(name.clone()))?;
        }
        // Inherit only syntax implicitly. The vocabulary and reservations
        // require an explicit parent, so literal-only profiles stay empty.
        let defaults = super::profiles::defaults();
        let mut merged = Self {
            side: defaults.side.clone(),
            format: defaults.format.clone(),
            ignore_ascii_case: defaults.ignore_ascii_case,
            ..Self::builder(&self.name)
        };
        for p in stack.into_iter().rev() {
            fn apply<T: Clone>(to: &mut Option<T>, from: &Option<T>) {
                if from.is_some() {
                    to.clone_from(from)
                }
            }
            apply(&mut merged.side, &p.side);
            apply(&mut merged.ignore_ascii_case, &p.ignore_ascii_case);
            apply(&mut merged.format.center, &p.format.center);
            apply(&mut merged.format.sided, &p.format.sided);
            apply(&mut merged.format.numbered, &p.format.numbered);
            apply(
                &mut merged.format.center_numbered,
                &p.format.center_numbered,
            );
            merged.protected.extend_from_slice(&p.protected);
            merged
                .protected_prefixes
                .extend_from_slice(&p.protected_prefixes);
            merged.review_prefixes.extend_from_slice(&p.review_prefixes);
            merged.direct_only.extend_from_slice(&p.direct_only);
            merged.helpers.extend(p.helpers.clone());
            merged.helper_format.extend(p.helper_format.clone());
            merged.bones.extend(p.bones.clone());
            merged.chains.extend(p.chains.clone());
        }
        CompiledProfile::build(merged)
    }
}
