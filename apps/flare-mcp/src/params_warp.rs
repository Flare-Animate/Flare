//! Parameters of Asset Warp's pin tools: the element a pin is on, and where the pin goes.

use schemars::JsonSchema;
use serde::Deserialize;

/// The element: the keyframe at `at`, its layer and its element.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct WarpTarget {
    /// Frame the element's keyframe starts at.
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
pub struct AddPin {
    #[serde(flatten)]
    pub target: WarpTarget,
    /// Where the pin is, [x, y] on the stage in document units. It must be within one element's
    /// size of the element.
    pub point: [f64; 2],
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MovePin {
    #[serde(flatten)]
    pub target: WarpTarget,
    /// The pin to drag, counted from 0 in the order placed.
    pub pin: usize,
    /// Where the pin goes, [x, y] on the stage in document units.
    pub to: [f64; 2],
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemovePin {
    #[serde(flatten)]
    pub target: WarpTarget,
    /// The pin to take away, counted from 0.
    pub pin: usize,
}
