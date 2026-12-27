//! Ready-to-use naming conventions compiled from the shipped profile files.
//! Each index is shared across calls. Clone [CompiledProfile::definition]
//! to derive a per-project convention without mutating the default.

use super::{BoneRule, CompiledProfile, Formats, NamingProfile, Sides};
use std::sync::OnceLock;

/// The complete editable default, embedded for hosts that offer a template.
pub const DEFAULT_TOML: &str = include_str!("../../profiles/default.toml");

macro_rules! bundled {
    ($name:ident, $file:literal, $description:literal) => {
        #[doc=$description]
        pub fn $name() -> &'static CompiledProfile {
            static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
            PROFILE.get_or_init(|| {
                let definition = include!(concat!(env!("OUT_DIR"), "/", $file, ".rs"));
                definition
                    .compile()
                    .expect(concat!("invalid profile ", $file))
            })
        }
    };
}

// The raw definition supplies omitted template fields to every profile.
// Keep it separate from the compiled index to avoid recursive initialization.
pub(super) fn defaults() -> &'static NamingProfile {
    static DATA: OnceLock<NamingProfile> = OnceLock::new();
    DATA.get_or_init(|| include!(concat!(env!("OUT_DIR"), "/default.rs")))
}

/// Default Unison naming convention. See [DEFAULT_TOML].
pub fn default() -> &'static CompiledProfile {
    static PROFILE: OnceLock<CompiledProfile> = OnceLock::new();
    PROFILE.get_or_init(|| defaults().compile().expect("invalid default profile"))
}
/// Canonical Unison profile, the same instance as [default].
pub use default as unison;
bundled!(
    studio,
    "studio",
    "Example project with helpers and local groups."
);
bundled!(generic, "generic", "Generic humanoid labels.");
bundled!(mixamo, "mixamo", "Namespaced Mixamo labels.");
bundled!(rigify, "rigify", "Selected Rigify deform labels.");
bundled!(mmd, "mmd", "Selected Japanese MMD labels.");
bundled!(
    literal,
    "literal",
    "Literal comparison without anatomical inference."
);

/// Compatibility adapter for 0.1 normalization. Its definition describes
/// canonical outputs. Exact fixed spellings precede historical normalization.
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
