//! Parameters of Modify > Shape > Smooth.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SmoothShapes {
    /// Frame the keyframe holding the shapes starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// The keyframe's elements to smooth, counted from 0 at the bottom. Elements that are not shapes
    /// are skipped; text must be broken apart first.
    pub elements: Vec<usize>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
