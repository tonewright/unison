use super::{BoneIdentity, BoneRole, BoneRule, NameEvidence, NameResolution, NamingProfile, Side};
use super::{
    ChainAddress, ChainNumbers, ChainRule,
    template::{LocalPattern, Spelling, number, padded, pattern},
};
use super::{Formats, NameReview};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt,
};

impl Formats {
    fn template(&self, sided: bool, numbered: bool) -> &str {
        match (sided, numbered) {
            (false, false) => &self.center,
            (true, false) => &self.sided,
            (false, true) => &self.center_numbered,
            (true, true) => &self.numbered,
        }
        .as_deref()
        .expect("resolved default format")
    }
}

/// Definition or inheritance error. Rule failures include the declaration key.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProfileError {
    /// Unsupported version, invalid profile name, side markers or reserved labels.
    InvalidProfile(String),
    /// Repeated identifier.
    Duplicate(String),
    /// Unknown parent.
    Missing(String),
    /// Cycle through this definition.
    Cycle(String),
    /// Invalid template.
    Pattern(String),
    /// Inconsistent rule.
    Rule(String, &'static str),
}

/// A destination convention cannot represent an identity safely.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormatError {
    /// Role or side isn't defined.
    Unsupported,
    /// Number required, out of range or unexpected.
    Segment,
    /// Protected, ambiguous or semantically inconsistent output.
    Conflict,
}
impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfile(name) => {
                write!(f, "invalid settings or version for profile {name:?}")
            }
            Self::Duplicate(name) => write!(f, "duplicate profile {name:?}"),
            Self::Missing(name) => write!(f, "missing parent profile {name:?}"),
            Self::Cycle(name) => write!(f, "profile inheritance cycle through {name:?}"),
            Self::Pattern(pattern) => write!(f, "invalid bone name pattern {pattern:?}"),
            Self::Rule(key, reason) => write!(f, "invalid bone rule {key:?} ({reason})"),
        }
    }
}
impl std::error::Error for ProfileError {}
impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "unsupported bone role or side",
            Self::Segment => "missing, unexpected or out-of-range segment",
            Self::Conflict => "spelling is reserved, ambiguous or changes the meaning of this bone",
        })
    }
}
impl std::error::Error for FormatError {}

#[derive(Default, Debug)]
struct Node {
    reserved: bool,
    review: bool,
    next: HashMap<u8, usize>,
    endings: HashMap<String, Vec<Hit>>,
    locals: Vec<(LocalPattern, NameEvidence)>,
}

#[derive(Debug)]
struct Hit {
    evidence: NameEvidence,
    width: usize,
    offset: i32,
}

#[derive(Debug, Default)]
struct Outputs {
    fixed: HashMap<Option<u32>, Spelling>,
    numbered: Option<Spelling>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Hints {
    pub twist: Option<BoneRole>,
    pub chain: Option<crate::chains::Kind>,
}

/// Validated, immutable lookup tables. Share by reference across threads.
/// Exact labels use a hash index. Numbered templates share a byte prefix
/// tree with suffix lookups at number boundaries.
#[derive(Debug)]
pub struct CompiledProfile {
    definition: NamingProfile,
    pub(super) legacy: bool,
    exact: HashMap<String, Vec<NameEvidence>>,
    prefixes: Vec<Node>,
    outputs: HashMap<(BoneRole, Option<Side>), Outputs>,
    protected: HashSet<String>,
    pub(super) direct_only: HashSet<BoneRole>,
    locals: HashMap<(BoneRole, Option<Side>), LocalPattern>,
    pub(super) hints: HashMap<BoneRole, Hints>,
}

fn invalid_text(s: &str) -> bool {
    s.trim().is_empty() || s.chars().any(char::is_control)
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

impl CompiledProfile {
    /// Display name supplied by the author.
    pub fn name(&self) -> &str {
        &self.definition.name
    }
    /// Resolved declaration for inspection or as the base of another profile.
    pub fn definition(&self) -> &NamingProfile {
        &self.definition
    }

    fn fold<'a>(&self, s: &'a str) -> Cow<'a, str> {
        if self.definition.ignore_ascii_case == Some(true)
            && s.bytes().any(|b| b.is_ascii_uppercase())
        {
            Cow::Owned(s.to_ascii_lowercase())
        } else {
            Cow::Borrowed(s)
        }
    }

    pub(super) fn build(mut profile: NamingProfile) -> Result<Self, ProfileError> {
        let rules = std::mem::take(&mut profile.bones);
        let chains = std::mem::take(&mut profile.chains);
        let helpers = std::mem::take(&mut profile.helpers);
        let placements = std::mem::take(&mut profile.helper_format);
        let mut this = Self {
            direct_only: profile
                .direct_only
                .iter()
                .map(|k| BoneRole::new(k))
                .collect(),
            definition: profile,
            legacy: false,
            exact: HashMap::new(),
            prefixes: vec![Node::default()],
            outputs: HashMap::new(),
            protected: HashSet::new(),
            locals: HashMap::new(),
            hints: HashMap::new(),
        };
        let p = &this.definition;
        let markers = p.side.as_ref().expect("default side markers");
        let (left, right) = (&markers.left, &markers.right);

        if invalid_text(left)
            || invalid_text(right)
            || this.fold(left) == this.fold(right)
            || p.protected
                .iter()
                .chain(&p.protected_prefixes)
                .chain(&p.review_prefixes)
                .any(|s| invalid_text(s))
        {
            return Err(ProfileError::InvalidProfile(p.name.clone()));
        }
        this.protected = p
            .protected
            .iter()
            .map(|s| this.fold(s).into_owned())
            .collect();
        let formats = p.format.clone();
        for numbered in [false, true] {
            for side in [None, Some(left.as_str())] {
                let text = formats.template(side.is_some(), numbered);
                pattern(text, "x", side, numbered, 0)?;
            }
        }
        let sides = [
            (Some(Side::Left), Some(left.to_owned())),
            (Some(Side::Right), Some(right.to_owned())),
        ];
        for prefix in &p.protected_prefixes {
            let key = this.fold(prefix);
            Self::prefix(&mut this.prefixes, &key).reserved = true;
        }
        for prefix in &p.review_prefixes {
            let key = this.fold(prefix);
            Self::prefix(&mut this.prefixes, &key).review = true;
        }
        for key in &p.direct_only {
            if !rules
                .get(key)
                .is_some_and(|rule| rule.chain.is_none() && rule.twist_of.is_none())
            {
                return Err(ProfileError::Rule(
                    key.clone(),
                    "direct_only requires an ordinary rule",
                ));
            }
        }
        for (key, rule) in &rules {
            this.add_rule(key, rule, &formats, &sides, None)?;
        }
        if helpers.is_empty() != placements.is_empty() {
            return Err(ProfileError::InvalidProfile(this.name().into()));
        }
        for (joint, name) in &helpers {
            for (form, pattern) in &placements {
                let role = super::helper::helper_role(joint, form)?;
                let rule = BoneRule {
                    pattern: Some(pattern.clone()),
                    numbered: form == "numbered",
                    ..BoneRule::new(name)
                };
                this.add_rule(joint, &rule, &formats, &sides, Some(role))?;
            }
        }
        this.definition.helpers = helpers;
        this.definition.helper_format = placements;

        for (family, rule) in &chains {
            this.add_chain(family, rule, &sides)?;
        }
        this.definition.chains = chains;
        this.check_twists()?;
        this.definition.bones = rules;
        Ok(this)
    }

    fn add_rule(
        &mut self,
        key: &str,
        rule: &BoneRule,
        formats: &Formats,
        sides: &[(Option<Side>, Option<String>)],
        helper: Option<BoneRole>,
    ) -> Result<(), ProfileError> {
        let error = |msg| ProfileError::Rule(key.to_owned(), msg);
        let role = rule.role.as_deref().unwrap_or(key);
        if !valid_key(role)
            || !valid_key(key)
            || invalid_text(&rule.name)
            || rule.aliases.iter().any(|s| invalid_text(s))
        {
            return Err(error("invalid role, key or stem"));
        }
        if rule.segment == Some(0)
            || rule.numbered && rule.segment.is_some()
            || !rule.numbered && rule.offset != 0
        {
            return Err(error("invalid segment or offset"));
        }
        let role = helper.unwrap_or_else(|| BoneRole::new(role));
        let hints = Hints {
            twist: rule.twist_of.as_deref().map(BoneRole::new),
            chain: rule.chain,
        };
        if hints.chain.is_some() && hints.twist.is_some()
            || self
                .hints
                .insert(role.clone(), hints.clone())
                .is_some_and(|h| h != hints)
        {
            return Err(error("inconsistent chain or twist semantics"));
        }
        let text = rule
            .pattern
            .as_deref()
            .unwrap_or_else(|| formats.template(rule.sided, rule.numbered));
        let variants = if rule.sided {
            sides
        } else {
            &[(None, None)][..]
        };
        let rule_key = BoneRole::new(key);
        for (side, marker) in variants {
            let identity = BoneIdentity {
                role: role.clone(),
                side: *side,
                segment: rule.segment,
            };
            for (i, name) in std::iter::once(&rule.name).chain(&rule.aliases).enumerate() {
                let spelling = pattern(text, name, marker.as_deref(), rule.numbered, rule.offset)?;
                let evidence = NameEvidence {
                    rule: rule_key.clone(),
                    alias: i.checked_sub(1),
                    identity: identity.clone(),
                    numbers: None,
                };
                self.insert(evidence, &spelling, rule.numbered);
                if i == 0 {
                    let out = self.outputs.entry((role.clone(), *side)).or_default();
                    let previous = if rule.numbered {
                        out.numbered.replace(spelling)
                    } else {
                        out.fixed.insert(rule.segment, spelling)
                    };
                    if previous.is_some() {
                        return Err(error("duplicate output for this identity"));
                    }
                }
            }
        }
        Ok(())
    }
    fn add_chain(
        &mut self,
        key: &str,
        rule: &ChainRule,
        sides: &[(Option<Side>, Option<String>)],
    ) -> Result<(), ProfileError> {
        let family = BoneRole::new(key);
        if !valid_key(key) || invalid_text(&rule.name) || self.hints.contains_key(&family) {
            return Err(ProfileError::Rule(
                key.into(),
                "invalid or reused family key",
            ));
        }
        self.hints.insert(
            family.clone(),
            Hints {
                chain: rule.kind,
                twist: None,
            },
        );
        let mut add =
            |text: &str, side: Option<Side>, marker: Option<&str>| -> Result<(), ProfileError> {
                let output = LocalPattern::new(text, &rule.name, marker)?;
                let mut input = output.clone();
                input.between = self.fold(&input.between).into_owned();
                input.after = self.fold(&input.after).into_owned();
                let prefix = self.fold(&output.before);
                let evidence = NameEvidence {
                    rule: family.clone(),
                    identity: BoneIdentity {
                        role: family.clone(),
                        side,
                        segment: None,
                    },
                    alias: None,
                    numbers: None,
                };
                Self::prefix(&mut self.prefixes, &prefix)
                    .locals
                    .push((input, evidence));
                self.locals.insert((family.clone(), side), output);
                Ok(())
            };
        if rule.pattern.contains("{side}") {
            for (side, marker) in sides {
                add(&rule.pattern, *side, marker.as_deref())?;
            }
            if let Some(text) = &rule.unsided {
                add(text, None, None)?;
            }
        } else if rule.unsided.is_some() {
            return Err(ProfileError::Rule(key.into(), "duplicate unsided pattern"));
        } else {
            add(&rule.pattern, None, None)?;
        }
        Ok(())
    }

    fn check_twists(&self) -> Result<(), ProfileError> {
        for (role, side) in self.outputs.keys() {
            if let Some(base) = &self.hints[role].twist
                && (!self
                    .outputs
                    .get(&(base.clone(), *side))
                    .is_some_and(|o| o.fixed.contains_key(&None))
                    || self.hints[base] != Hints::default())
            {
                return Err(ProfileError::Rule(
                    role.as_str().into(),
                    "twist needs a plain limb on the same side",
                ));
            }
        }
        Ok(())
    }

    fn insert(&mut self, evidence: NameEvidence, s: &Spelling, numbered: bool) {
        let key = self.fold(&s.before);
        if !numbered {
            self.exact
                .entry(key.into_owned())
                .or_default()
                .push(evidence);
            return;
        }
        let suffix = self.fold(&s.after).into_owned();
        Self::prefix(&mut self.prefixes, &key)
            .endings
            .entry(suffix)
            .or_default()
            .push(Hit {
                evidence,
                width: s.width,
                offset: s.offset,
            });
    }

    fn prefix<'a>(nodes: &'a mut Vec<Node>, key: &str) -> &'a mut Node {
        let mut node = 0;
        for byte in key.bytes() {
            let next = nodes.len();
            node = *nodes[node].next.entry(byte).or_insert(next);
            if node == next {
                nodes.push(Node::default())
            }
        }
        &mut nodes[node]
    }

    // Most numbered labels produce one hit. Avoid allocating space for
    // four evidence records per bone while still retaining every tie.
    fn record(out: &mut Vec<NameEvidence>, evidence: NameEvidence) {
        if out.is_empty() {
            out.reserve_exact(1);
        }
        out.push(evidence);
    }

    // The same traversal checks prefix reservations and numbered templates.
    // A longer reserved prefix overrides even a successful earlier hit.
    fn collect_unreserved(&self, key: &str, out: &mut Vec<NameEvidence>) -> Result<(), NameReview> {
        let mut node = &self.prefixes[0];
        let mut review = false;
        for (pos, b) in key.bytes().enumerate() {
            review |= node.review;
            if node.reserved {
                return Err(NameReview::Protected);
            }
            if b.is_ascii_digit() && (!node.endings.is_empty() || !node.locals.is_empty()) {
                let text = &key[pos..];
                // Invalid numbers after a family prefix must not trigger a literal match.
                review |= !node.locals.is_empty() && pos != 0;
                if let Some((n, tail)) = number(text) {
                    if let Some(hits) = node.endings.get(tail) {
                        for hit in hits {
                            if padded(text, tail, hit.width)
                                && let Some(segment) =
                                    n.checked_add_signed(hit.offset).filter(|v| *v != 0)
                            {
                                let mut evidence = hit.evidence.clone();
                                evidence.identity.segment = Some(segment);
                                Self::record(out, evidence);
                            }
                        }
                    }
                    for (pattern, evidence) in &node.locals {
                        if let Some((chain, joint)) = pattern.read(text, n, tail) {
                            Self::record(
                                out,
                                NameEvidence {
                                    numbers: Some(ChainNumbers { chain, joint }),
                                    ..evidence.clone()
                                },
                            );
                        }
                    }
                }
            }
            let Some(&next) = node.next.get(&b) else {
                break;
            };
            node = &self.prefixes[next];
        }
        if node.reserved {
            return Err(NameReview::Protected);
        }
        if (review || node.review) && out.is_empty() {
            return Err(NameReview::UnsupportedForm);
        }
        Ok(())
    }

    /// Parse one full label without trimming nonblank text.
    pub fn parse(&self, label: &str) -> NameResolution {
        self.explain(label).0
    }

    /// Return all matching rules in stable identity, rule and alias order.
    /// Multiple hits for one identity do not make a tie.
    pub fn explain(&self, label: &str) -> (NameResolution, Vec<NameEvidence>) {
        self.lookup(label)
            .unwrap_or_else(|_| (NameResolution::Protected, vec![]))
    }

    pub(super) fn lookup(
        &self,
        label: &str,
    ) -> Result<(NameResolution, Vec<NameEvidence>), NameReview> {
        if label.trim_start().is_empty() {
            return Ok((NameResolution::Unnamed, vec![]));
        }
        let normalized;
        // Explicit canonical names must survive historical shortcuts such as pelvis to hips.
        let label = if self.legacy && !self.exact.contains_key(label) {
            normalized = crate::names::word(label);
            &normalized
        } else {
            label
        };
        let key = self.fold(label);
        if self.protected.contains(key.as_ref()) {
            return Err(NameReview::Protected);
        }
        let mut hits = self.exact.get(key.as_ref()).cloned().unwrap_or_default();
        self.collect_unreserved(&key, &mut hits)?;
        hits.sort_unstable_by(|a, b| {
            (&a.identity, &a.rule, a.alias).cmp(&(&b.identity, &b.rule, b.alias))
        });
        let Some(first) = hits.first() else {
            // The import grammar also recognizes scoped and deform-prefixed
            // local labels. Without a parsed family there is no strand policy.
            if self.legacy && crate::names::chain(label) {
                return Err(NameReview::UnsupportedForm);
            }
            return Ok((NameResolution::Unknown, hits));
        };
        let result = if hits.last().unwrap().identity == first.identity {
            NameResolution::Recognized(first.identity.clone())
        } else {
            let mut ids: Vec<_> = hits.iter().map(|e| e.identity.clone()).collect();
            ids.dedup();
            NameResolution::Ambiguous(ids)
        };
        Ok((result, hits))
    }

    /// Translate a local address, preserving both indices and side. An
    /// absent family or side, zero index, ambiguity or reservation fails.
    pub fn format_local(&self, address: &ChainAddress) -> Result<String, FormatError> {
        let pattern = self
            .locals
            .get(&(address.family.clone(), address.side))
            .ok_or(FormatError::Unsupported)?;
        let ChainNumbers { chain, joint } = address.numbers;
        if chain == 0 || joint == 0 {
            return Err(FormatError::Segment);
        }
        let name = pattern.render(chain, joint);
        if self.analyze_label(&name).address().as_ref() == Some(address) {
            Ok(name)
        } else {
            Err(FormatError::Conflict)
        }
    }

    /// Emit the preferred spelling only when it parses back to this identity.
    /// Fixed segments take precedence over a variable numbering rule.
    pub fn format(&self, id: &BoneIdentity) -> Result<String, FormatError> {
        if self.locals.contains_key(&(id.role.clone(), id.side)) {
            return Err(FormatError::Segment);
        }
        let out = self
            .outputs
            .get(&(id.role.clone(), id.side))
            .ok_or(FormatError::Unsupported)?;
        let name = if let Some(s) = out.fixed.get(&id.segment) {
            s.before.clone()
        } else {
            let s = out.numbered.as_ref().ok_or(FormatError::Segment)?;
            let n = id
                .segment
                .filter(|v| *v != 0)
                .and_then(|v| u32::try_from(i64::from(v) - i64::from(s.offset)).ok())
                .ok_or(FormatError::Segment)?;
            format!("{}{:0width$}{}", s.before, n, s.after, width = s.width)
        };
        if self.parse(&name).unique() == Some(id) {
            Ok(name)
        } else {
            Err(FormatError::Conflict)
        }
    }
}
