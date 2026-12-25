//! Parameters of Expand Fill, Soften Fill Edges and Convert Lines to Fills.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GrowShapes {
    /// expand (the fill grows, or shrinks with inset), soften (its edge becomes bands) or lines
    /// (each line becomes a filled outline of its width).
    pub op: String,
    /// Frame the keyframe holding the shapes starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// The keyframe's elements to change, counted from 0 at the bottom.
    pub elements: Vec<usize>,
    /// How far, in document units. Expand defaults to 4 and soften to 8.
    pub distance: Option<f64>,
    /// Shrink the fill instead of growing it (expand and soften).
    pub inset: Option<bool>,
    /// The bands a soften makes, from 1 to 16; 4 by default.
    pub steps: Option<u32>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
