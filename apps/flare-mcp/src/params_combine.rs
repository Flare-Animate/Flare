//! Parameters of Combine Objects.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CombineShapes {
    /// union, intersect, punch or crop.
    pub op: String,
    /// Frame the keyframe holding the shapes starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// The keyframe's elements to combine, counted from 0 at the bottom; the highest is the top.
    pub elements: Vec<usize>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
