//! Parameters of Modify > Transform > Envelope and Distort.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EnvelopeBend {
    /// Frame the keyframe holding the shapes starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// The keyframe's elements to bend, counted from 0 at the bottom. Each must be a shape or a
    /// drawing object; symbols, bitmaps and groups must be broken apart first.
    pub elements: Vec<usize>,
    /// The control point to move, 0 to 15 row by row from the top-left (the corners are 0, 3, 15
    /// and 12).
    pub index: usize,
    /// Where that point goes, in stage units.
    pub x: f64,
    pub y: f64,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DistortBend {
    /// Frame the keyframe holding the shapes starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// The keyframe's elements to reshape, counted from 0 at the bottom.
    pub elements: Vec<usize>,
    /// The frame's handle to move: 0 to 3 the corners (clockwise from the top-left), 4 to 7 the
    /// middles of the top, right, bottom and left sides.
    pub corner: usize,
    /// Where that handle goes, in stage units.
    pub x: f64,
    pub y: f64,
    /// A corner's neighbour along the move goes the other way by as much (a taper).
    #[serde(default)]
    pub taper: bool,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
