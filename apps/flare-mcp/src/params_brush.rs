//! Parameters of the Brush tool.

use schemars::JsonSchema;
use serde::Deserialize;

/// The arguments of `brush_stroke`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct BrushStrokes {
    /// The strokes, laid in order, each above the one before: a stroke is its points on the
    /// stage of the first scene, each [x, y] at full pressure or [x, y, pressure] with the pen's
    /// pressure, 0 to 1. At most 4096 strokes, 16384 points in a stroke and 1000000 in all; a
    /// stroke that does not move is skipped and named in `skipped`.
    pub strokes: Vec<Vec<Vec<f64>>>,
    /// Width at full pressure in stage units, 1 to 200; defaults to 12, as the desktop starts.
    pub size: Option<f64>,
    /// Paint color, RRGGBB or RRGGBBAA hex. Defaults to black.
    pub color: Option<String>,
    /// A ready-made brush: plain (the default), pencil, ink, grease-pencil, calligraphy,
    /// vector, animate, g-pen, mapping-pen, turnip-pen, brush-pen, dry-brush, bristle, charcoal,
    /// chalk or crayon.
    pub profile: Option<String>,
    /// How opaque the paint is, 0 to 100 (%); the profile's when omitted.
    pub flow: Option<f32>,
    /// Samples averaged to steady the hand, 0 (off) to 40; the profile's when omitted. It
    /// averages over the points given, so a stroke of a few far-apart points is pulled
    /// straight: give points a few units apart, or 0.
    pub stabilizer: Option<u8>,
    /// How the hand is steadied: `average` (the default, over `stabilizer` points), `string`
    /// (the line pulled behind the points on a string `string_length` long) or `off`.
    /// `catch-up` draws as `average`, since points handed over have no pauses.
    pub steady: Option<String>,
    /// The string's length in stage units for `steady` `string`, 1 to 400; defaults to 40.
    pub string_length: Option<f64>,
    /// A ruler that guides each stroke: `parallel` (lines at `guide_angle`), `perspective`
    /// (lines to the `guide_points` vanishing points, 1 to 3; each stroke takes the one it first
    /// heads for) or `ellipse` (concentric about the one point of `guide_points`, turned by
    /// `guide_angle`, as round as `guide_ratio`).
    pub guide: Option<String>,
    /// The ruler's points, each [x, y] on the stage.
    pub guide_points: Option<Vec<[f64; 2]>>,
    /// Degrees, up positive: the parallel lines' angle, or the ellipses' turn.
    pub guide_angle: Option<f64>,
    /// The ellipses' short axis over their long one, 0.05 to 1; defaults to 0.5.
    pub guide_ratio: Option<f64>,
    /// How long the start of each stroke tapers in, in stage units; with `taper_end`.
    pub taper_start: Option<f64>,
    /// How long the end of each stroke tapers out, in stage units; with `taper_start`.
    pub taper_end: Option<f64>,
    /// How far the centre line may be simplified, in stage units, 0 to 100; defaults to 2, the
    /// desktop's at 100% zoom.
    pub smoothing: Option<f64>,
    /// Frame drawn on; defaults to 0.
    pub frame: Option<u32>,
    /// Length of a new keyframe in frames; by default it runs to the end of the scene.
    pub duration: Option<u32>,
    /// Layer id; by default the topmost that can take art, or a new "Layer 1".
    pub layer: Option<String>,
    /// Merge Drawing, as for `draw_rect`: strokes cut and join the layer's merged drawing.
    /// Defaults to false, drawing objects.
    pub merge: Option<bool>,
    /// How the paint is laid: `normal` (over everything, the default), `behind` (only where the
    /// layer has nothing painted, under its drawing) or `inside` (only within the fill each
    /// stroke starts in, under the lines; started on the empty stage, as `behind`).
    pub mode: Option<String>,
    /// Draw as the Paint Brush instead: each stroke is a variable-width line in `color`, its
    /// width following the pressure, the profile's pressure curve and tapers (the Width tool can
    /// reshape it), not a filled outline. The Paint Brush has no modes, so `mode` must be normal
    /// or left out; the tip, texture and stabilizer settings do not apply to it.
    pub paint_brush: Option<bool>,
    /// An art brush: the library symbol (by name or id) laid along each stroke. `art_kind` is
    /// `stretch` (the default: its shapes bent along the line, as wide across it as `size`) or
    /// `pattern` (its instances repeated along it, each `spacing` artwork-lengths apart).
    pub art: Option<String>,
    pub art_kind: Option<String>,
    pub spacing: Option<f64>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}
