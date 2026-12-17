//! A shape's fill for an agent: a linear or radial gradient with its stops and spread, or a
//! picture from the library, set on a keyframe's shape as one undo step
//! (`flare_tools::paint::set_fill`, as `flare fill` and the Fill panel use).

use flare_core::{BitmapId, Transform2D};
use flare_document::{GradientKind, GradientStop};
use flare_tools::ops::SpanRef;
use flare_tools::paint::{FillSpec, parse_spread, set_fill};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::color::parse_color;
use crate::ops::{apply, first_scene, parse_id, target_layer};
use crate::server::{FlareServer, Outcome, State};

/// One colour stop: where it sits from 0 (the start) to 1 (the end), and its colour.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct Stop {
    pub offset: f64,
    /// RRGGBB or RRGGBBAA, with or without '#'.
    pub color: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetFillGradient {
    /// Frame the shape's keyframe starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[serde(default)]
    pub element: usize,
    /// "linear" (the default) or "radial".
    pub kind: Option<String>,
    /// Linear: the start point; radial: the centre. [x, y] in document units.
    pub from: Option<[f64; 2]>,
    /// Linear: the end point; radial: a point on the edge, whose distance from the centre is the
    /// radius. [x, y] in document units.
    pub to: Option<[f64; 2]>,
    /// Linear only, in place of `from` and `to`: lay the gradient across the shape's bounds at
    /// this angle in degrees (0 left to right, 90 top to bottom).
    pub angle: Option<f64>,
    /// With `angle`: how far it runs, percent of corner to corner along the angle, 1 to 400;
    /// defaults to 100 (reaches the bounds).
    pub length: Option<f64>,
    /// The colour stops in order of offset: 2 to 15 of them.
    pub stops: Vec<Stop>,
    /// "pad" (the default), "reflect" or "repeat": what lies beyond the ends.
    pub spread: Option<String>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetFillBitmap {
    /// Frame the shape's keyframe starts at.
    pub at: u32,
    /// Layer id; the first layer when left out.
    pub layer: Option<String>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[serde(default)]
    pub element: usize,
    /// The library bitmap's id (from get_info or convert_to_bitmap).
    pub bitmap: String,
    /// Repeat the picture across the shape (otherwise it is shown once, in its own rectangle).
    #[serde(default)]
    pub tiled: bool,
    /// Sample the picture smoothly when scaled, rather than showing its pixels.
    #[serde(default)]
    pub smooth: bool,
    /// Six numbers [a, b, c, d, e, f] placing the picture's pixels in the shape's space; the
    /// identity when left out.
    pub matrix: Option<[f64; 6]>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[tool_router(router = fill_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Fill a shape with a gradient: linear or radial, with 2 to 15 colour stops in order of offset (each offset 0 to 1, colour RRGGBB or RRGGBBAA) and a spread of pad, reflect or repeat. The shape keeps its outline. Refused with the reason when the stops are out of order or too many, or the points coincide; nothing changes then. One undo step (needs write access)."
    )]
    fn set_fill_gradient(&self, Parameters(a): Parameters<SetFillGradient>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let kind = match a.kind.as_deref().unwrap_or("linear") {
                "linear" => GradientKind::Linear,
                "radial" => GradientKind::Radial,
                other => return Err(format!("kind is \"linear\" or \"radial\", not {other:?}")),
            };
            let stops = a
                .stops
                .iter()
                .map(|stop| {
                    let color = parse_color(&stop.color)?;
                    GradientStop::new(stop.offset, color).map_err(|e| e.to_string())
                })
                .collect::<Result<Vec<_>, String>>()?;
            let spread = parse_spread(a.spread.as_deref().unwrap_or("pad"))?;
            let point =
                |p: [f64; 2]| flare_core::DocumentPoint::new(p[0], p[1]).map_err(|e| e.to_string());
            let spec = match (a.angle, a.from, a.to) {
                (Some(_), _, _) if kind != GradientKind::Linear => {
                    return Err("an angle makes a linear gradient; a radial one has none".into());
                }
                (Some(degrees), None, None) => FillSpec::AngledGradient {
                    degrees,
                    length_percent: a.length.unwrap_or(100.0),
                    spread,
                    stops,
                },
                (None, Some(from), Some(to)) => FillSpec::Gradient {
                    kind,
                    from: point(from)?,
                    to: point(to)?,
                    spread,
                    stops,
                },
                _ => return Err("give `from` and `to`, or `angle` alone".into()),
            };
            fill_shape(state, a.at, a.layer.as_deref(), a.element, &spec)
        })
    }

    #[tool(
        description = "Fill a shape with a picture from the library (a bitmap id from get_info or convert_to_bitmap): shown once in its own rectangle, or tiled across the shape with `tiled`; `matrix` places it, `smooth` samples it smoothly. Refused when the picture is not in the project, is larger than 2048 by 2048 pixels, or its matrix flattens it; nothing changes then. One undo step (needs write access)."
    )]
    fn set_fill_bitmap(&self, Parameters(a): Parameters<SetFillBitmap>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let bitmap = BitmapId::from_uuid(parse_id(&a.bitmap, "bitmap")?);
            let transform = match a.matrix {
                Some(m) => Transform2D::new(glamx::DAffine2::from_cols_array(&m))
                    .map_err(|e| e.to_string())?,
                None => Transform2D::IDENTITY,
            };
            let spec = FillSpec::Bitmap {
                bitmap,
                transform,
                tiled: a.tiled,
                smooth: a.smooth,
            };
            fill_shape(state, a.at, a.layer.as_deref(), a.element, &spec)
        })
    }
}

/// Sets the shape's fill through the library and reports the revision (or that nothing changed).
fn fill_shape(
    state: &mut State,
    at: u32,
    layer: Option<&str>,
    element: usize,
    spec: &FillSpec,
) -> Result<serde_json::Value, String> {
    let scene = first_scene(state)?;
    let at = SpanRef {
        layer: target_layer(state, layer)?,
        start: at,
        element,
    };
    let commands =
        set_fill(state.session.document(), scene, at, spec).map_err(|e| e.to_string())?;
    match commands {
        Some(commands) => apply(state, commands),
        None => Ok(json!({ "revision": state.session.revision(), "unchanged": true })),
    }
}
