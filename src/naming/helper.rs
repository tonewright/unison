use super::{BoneIdentity, BoneRole, ProfileError, Side};

/// Placement relative to a joint. Numbers carry no implied direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperPlacement {
    /// Anterior.
    Front,
    /// Middle.
    Mid,
    /// Posterior.
    Back,
    /// Explicit one-based helper number.
    Numbered(u32),
}

/// Semantic description of a joint helper, independent of display spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Helper<'a> {
    /// Joint key shared across conventions.
    pub joint: &'a str,
    /// Anatomical side.
    pub side: Side,
    /// Authored position or number.
    pub placement: HelperPlacement,
}

// Colon cannot occur in an authored role. This keeps helper keys distinct
// from arbitrary ordinary roles without changing the public identity shape.
pub(super) fn helper_role(joint: &str, form: &str) -> Result<BoneRole, ProfileError> {
    if !matches!(form, "front" | "mid" | "back" | "numbered") {
        return Err(ProfileError::Rule(form.into(), "unknown helper placement"));
    }
    Ok(BoneRole::new(&format!("helper:{joint}:{form}")))
}

impl BoneIdentity {
    /// Recover helper metadata for identities supplied by a helper template.
    pub fn helper(&self) -> Option<Helper<'_>> {
        let (joint, form) = self
            .role
            .as_str()
            .strip_prefix("helper:")?
            .split_once(':')?;
        let placement = match (form, self.segment) {
            ("front", None) => HelperPlacement::Front,
            ("mid", None) => HelperPlacement::Mid,
            ("back", None) => HelperPlacement::Back,
            ("numbered", Some(number)) if number > 0 => HelperPlacement::Numbered(number),
            _ => return None,
        };
        Some(Helper {
            joint,
            side: self.side?,
            placement,
        })
    }
}
