//! Parameters of the Rectangle and Oval Primitive tools: the box to draw one in, and the options
//! a primitive is set to.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::params_shapes::ShapeLook;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DrawRectPrimitive {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Every corner's radius (stage units; negative turns the corners inwards). Left out with
    /// `radii` too, the corners are square.
    pub radius: Option<f64>,
    /// Each corner's radius: top-left, top-right, bottom-right, bottom-left.
    pub radii: Option<[f64; 4]>,
    #[serde(flatten)]
    pub look: ShapeLook,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DrawOvalPrimitive {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Where the arc starts, in degrees clockwise from three o'clock (0 to 360). Named apart from
    /// `start`, the first frame.
    pub arc_start: Option<f64>,
    /// Where the arc ends, in degrees. Equal to `arc_start`: the whole oval.
    pub arc_end: Option<f64>,
    /// The hole's radius as a percentage of the oval's (0 to 99).
    pub inner: Option<f64>,
    /// Leave the part as an open arc: a line with no fill (needs a stroke).
    pub open: Option<bool>,
    #[serde(flatten)]
    pub look: ShapeLook,
}

/// The primitive a read or change names: the keyframe at `at`, its layer and its element.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct PrimitiveTarget {
    /// Frame the primitive's keyframe starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[serde(default)]
    pub element: usize,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

/// The options to set on a primitive; each left out stays as it is.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPrimitive {
    #[serde(flatten)]
    pub target: PrimitiveTarget,
    pub w: Option<f64>,
    pub h: Option<f64>,
    /// A Rectangle's radius for every corner.
    pub radius: Option<f64>,
    /// A Rectangle's radius for each corner: top-left, top-right, bottom-right, bottom-left.
    pub radii: Option<[f64; 4]>,
    /// An Oval's start angle, degrees.
    pub arc_start: Option<f64>,
    /// An Oval's end angle, degrees.
    pub arc_end: Option<f64>,
    /// An Oval's hole, as a percentage of its radius (0 to 99).
    pub inner: Option<f64>,
    /// An Oval's part: true closes it, false leaves an open arc (no fill; needs a stroke).
    pub closed: Option<bool>,
}
