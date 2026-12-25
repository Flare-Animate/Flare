//! Parameters of the width tools: the stroke a width edit is on, and the change it makes.

use schemars::JsonSchema;
use serde::Deserialize;

/// The stroke: the keyframe at `at`, its layer and its element.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct WidthTarget {
    /// Frame the stroke's keyframe starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[serde(default)]
    pub element: usize,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetProfile {
    #[serde(flatten)]
    pub target: WidthTarget,
    /// A built-in profile: "taper_both", "taper_start", "taper_end", "bulge", "pinch", or "uniform"
    /// to make the stroke one width all along. Left out when `saved` names one.
    pub preset: Option<String>,
    /// A profile saved under this name (width_save_profile), instead of a built-in one.
    pub saved: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SaveProfile {
    #[serde(flatten)]
    pub target: WidthTarget,
    /// The name to keep the stroke's profile under (at most 40 characters).
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ForgetProfile {
    /// The saved profile to take out of the settings.
    pub name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddPoint {
    #[serde(flatten)]
    pub target: WidthTarget,
    /// Where along the stroke, 0 at its start and 1 at its end (by length).
    pub t: f32,
    /// Left half-width as a factor of the stroke's width (1 is the width set in Properties).
    /// Left out, the stroke's width at that place.
    pub left: Option<f32>,
    /// Right half-width, as left. Left out, the stroke's width at that place.
    pub right: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MovePoint {
    #[serde(flatten)]
    pub target: WidthTarget,
    /// The width point to change, counted from 0 in the order along the stroke.
    pub index: usize,
    /// A new position along the stroke, 0 to 1. Left out, it stays.
    pub t: Option<f32>,
    /// New left factor; left out, it stays.
    pub left: Option<f32>,
    /// New right factor; left out, it stays.
    pub right: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemovePoint {
    #[serde(flatten)]
    pub target: WidthTarget,
    /// The width point to take away, counted from 0.
    pub index: usize,
}
