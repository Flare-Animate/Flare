//! The built-in width profiles. They are defined here from scratch; Animate's presets are not
//! copied.

use super::profile::{WidthPoint, WidthProfile};

/// The profiles the Width tool and the command line offer by name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ProfilePreset {
    #[default]
    Uniform,
    TaperBoth,
    TaperStart,
    TaperEnd,
    Bulge,
    Pinch,
}

impl ProfilePreset {
    pub const ALL: [ProfilePreset; 6] = [
        ProfilePreset::Uniform,
        ProfilePreset::TaperBoth,
        ProfilePreset::TaperStart,
        ProfilePreset::TaperEnd,
        ProfilePreset::Bulge,
        ProfilePreset::Pinch,
    ];

    /// The name used in commands and the command line (`taper_both` and so on).
    pub fn key(self) -> &'static str {
        match self {
            ProfilePreset::Uniform => "uniform",
            ProfilePreset::TaperBoth => "taper_both",
            ProfilePreset::TaperStart => "taper_start",
            ProfilePreset::TaperEnd => "taper_end",
            ProfilePreset::Bulge => "bulge",
            ProfilePreset::Pinch => "pinch",
        }
    }

    /// The preset a name gives; case, spaces and hyphens do not matter.
    pub fn from_key(s: &str) -> Option<ProfilePreset> {
        let s = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        ProfilePreset::ALL.into_iter().find(|p| p.key() == s)
    }

    /// The profile this preset is; `None` for Uniform.
    pub fn profile(self) -> Option<WidthProfile> {
        let p = |t, w| WidthPoint::new(t, w, w);
        let points = match self {
            ProfilePreset::Uniform => return None,
            ProfilePreset::TaperBoth => vec![p(0.0, 0.0), p(0.5, 1.0), p(1.0, 0.0)],
            ProfilePreset::TaperStart => vec![p(0.0, 0.0), p(0.4, 1.0), p(1.0, 1.0)],
            ProfilePreset::TaperEnd => vec![p(0.0, 1.0), p(0.6, 1.0), p(1.0, 0.0)],
            ProfilePreset::Bulge => vec![p(0.0, 0.4), p(0.5, 1.6), p(1.0, 0.4)],
            ProfilePreset::Pinch => vec![p(0.0, 1.0), p(0.5, 0.25), p(1.0, 1.0)],
        };
        WidthProfile::new(points)
    }
}
