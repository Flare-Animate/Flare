//! The arguments of `draw_line` and `add_stick_figure`.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DrawLine {
    /// The points of the drag, [x, y] each, at least two: a line uses the first and the last, a
    /// Pencil mode every one.
    pub points: Vec<[f64; 2]>,
    /// "line" (the Line tool, the default), "straighten", "smooth" or "ink" (the Pencil's modes).
    pub mode: Option<String>,
    /// Hold a line to the nearest of eight directions, as Shift does.
    pub constrain: Option<bool>,
    /// How far a Pencil line may stray from the drag, in stage units; defaults to 2.
    pub tolerance: Option<f32>,
    /// Line color, RRGGBB or RRGGBBAA hex. Defaults to black.
    pub color: Option<String>,
    /// Line width; defaults to 2.
    pub width: Option<f64>,
    /// First frame; defaults to the frame `goto_frame` last went to (0 at first).
    pub start: Option<u32>,
    /// Frames the line lasts when it starts a keyframe; defaults to 1.
    pub duration: Option<u32>,
    /// Layer id; defaults to the topmost layer that is not a folder or the camera.
    pub layer: Option<String>,
    /// Merge Drawing instead of a drawing object, as Object Drawing off does. Defaults to false.
    pub object_drawing: Option<bool>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddStickFigure {
    /// The middle of the figure; defaults to the middle of the stage.
    pub x: Option<f64>,
    /// The top of the head; defaults to a tenth of the stage's height down.
    pub top: Option<f64>,
    /// How tall the figure is; defaults to four fifths of the stage's height.
    pub height: Option<f64>,
    /// Line width; defaults to 4.
    pub line_width: Option<f64>,
    /// Line color, RRGGBB or RRGGBBAA hex. Defaults to black.
    pub color: Option<String>,
    /// First frame; defaults to the frame `goto_frame` last went to.
    pub start: Option<u32>,
    /// Drawing objects (true, the default) or Merge Drawing (false).
    pub object_drawing: Option<bool>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
    /// Make it poseable: a symbol for each limb, one holding them and a rig with a bone for each,
    /// on one layer, instead of six layers of drawings. Defaults to false.
    pub rig: Option<bool>,
}
