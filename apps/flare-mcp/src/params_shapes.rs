//! The arguments of `draw_pen`, `draw_oval` and `draw_polystar`.

use schemars::JsonSchema;
use serde::Deserialize;

/// Where a shape goes and how it is painted, as for `draw_rect`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ShapeLook {
    /// Fill, RRGGBB or RRGGBBAA hex. Defaults to black. An open pen path with no `stroke` is
    /// drawn as a line in this color.
    pub color: Option<String>,
    /// Outline color, RRGGBB or RRGGBBAA hex. No outline when omitted.
    pub stroke: Option<String>,
    /// Outline width; defaults to 2.
    pub stroke_width: Option<f64>,
    /// Outline pattern: solid (default), dashed, dotted, stipple, hatched, ragged, herringbone,
    /// rope or zigzag. Needs a stroke.
    pub stroke_style: Option<String>,
    /// First frame; defaults to the frame `goto_frame` last went to (0 at first).
    pub start: Option<u32>,
    /// Frames the shape lasts when it starts a keyframe; defaults to 1.
    pub duration: Option<u32>,
    /// Layer id; defaults to the topmost layer that is not a folder or the camera.
    pub layer: Option<String>,
    /// Merge Drawing (Object Drawing off), as for `draw_rect`. `object_drawing: false` means the
    /// same. Defaults to a drawing object.
    pub merge: Option<bool>,
    /// The Object Drawing switch: false is Merge Drawing. Defaults to true; `merge` wins.
    pub object_drawing: Option<bool>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
    /// A gradient or library-picture fill in place of the colour.
    #[serde(flatten)]
    pub fill: crate::params_draw_fill::DrawFill,
}

impl ShapeLook {
    /// Whether the shape is Merge Drawing.
    pub fn merged(&self) -> bool {
        self.merge.unwrap_or(!self.object_drawing.unwrap_or(true))
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DrawOval {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(flatten)]
    pub look: ShapeLook,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DrawPolystar {
    /// The center, [x, y].
    pub center: [f64; 2],
    pub radius: f64,
    /// Corners, or points of a star: 3 to 64. Defaults to 5.
    pub sides: Option<u32>,
    /// Degrees clockwise from straight up that the first corner points. Defaults to 0.
    pub rotation: Option<f64>,
    /// Makes a star whose inner radius is this fraction (0.05 to 0.95) of the outer one.
    pub inner: Option<f64>,
    #[serde(flatten)]
    pub look: ShapeLook,
}

/// One point of a Pen path.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct PenPoint {
    pub x: f64,
    pub y: f64,
    /// Where the drag from this point went, [x, y]: it curves the path after the point.
    pub handle: Option<[f64; 2]>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DrawPen {
    /// The points in order: at least two, three when closed, at most 10000.
    pub points: Vec<PenPoint>,
    /// Close the path back to its first point, which fills it. Defaults to false, a stroked line.
    pub closed: Option<bool>,
    #[serde(flatten)]
    pub look: ShapeLook,
}
