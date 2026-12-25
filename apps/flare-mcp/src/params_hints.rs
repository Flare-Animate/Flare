//! Parameters of the shape hint tools: the shape tween a hint edit is on, and the hint it changes.

use schemars::JsonSchema;
use serde::Deserialize;

/// The shape tween: a frame of it, or the keyframe it ends on, and its layer.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct HintTarget {
    /// A frame inside the shape tween, or the first frame of the keyframe it ends on.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

/// One hint, named by its letter (`a` for the first).
#[derive(Debug, Deserialize, JsonSchema)]
pub struct HintLetter {
    #[serde(flatten)]
    pub target: HintTarget,
    /// The hint's letter, `a` to `z`.
    pub letter: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HintMove {
    #[serde(flatten)]
    pub target: HintTarget,
    /// The hint's letter, `a` to `z`.
    pub letter: String,
    /// Which end: "start" (on the keyframe the tween starts at) or "end" (on the one it ends on).
    pub side: String,
    /// Where it is dropped, in layer units; it snaps to the nearest point on that keyframe's outline.
    pub x: f64,
    pub y: f64,
}
