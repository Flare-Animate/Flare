//! The Line tool, the Pencil's modes, the stroke styles and the stick figure through the MCP
//! server. The shaping is `flare_tools::stroke_mode` and `flare_tools::stick_figure`, shared with
//! the desktop app and the command line.

use emath::Pos2;
use flare_core::Rgba8;
use flare_document::Stroke;
use flare_tools::stick_figure::{self, StickFigure};
use flare_tools::stroke_mode::{self, PencilMode, StrokeStyle};
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, color_or, duration, first_scene, target_layer};
use crate::params_strokes::{AddStickFigure, DrawLine};
use crate::server::{FlareServer, Outcome};

#[tool_router(router = stroke_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "List the stroke styles a drawn line has (straight, smooth, ink, brush), which tool or Pencil mode makes each, and the Pencil's modes (straighten, smooth, ink)."
    )]
    fn get_stroke_modes(&self) -> Outcome {
        self.read(|_| {
            let styles: Vec<Value> = StrokeStyle::ALL
                .into_iter()
                .map(|s| json!({ "style": s.name() }))
                .collect();
            let modes: Vec<Value> = PencilMode::ALL
                .into_iter()
                .map(|m| json!({ "pencil_mode": m.name(), "style": m.style().name() }))
                .collect();
            Ok(json!({ "styles": styles, "pencil_modes": modes,
                "default_pencil_mode": PencilMode::default().name() }))
        })
    }

    #[tool(
        description = "Draw a line as the Line tool does (mode \"line\": straight from the first point to the last, `constrain` holds it to 45-degree steps) or as the Pencil does in the mode \"straighten\", \"smooth\" or \"ink\" (a freehand drag through every point). It joins the layer's keyframe at `start` as one more element. `object_drawing` false is Merge Drawing. The reply names the `stroke_style` it made. Fewer than two distinct points is refused. One undo step (needs write access)."
    )]
    fn draw_line(&self, Parameters(args): Parameters<DrawLine>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let points: Vec<Pos2> = args
                .points
                .iter()
                .map(|[x, y]| Pos2::new(*x as f32, *y as f32))
                .collect();
            let color = color_or(args.color.as_deref(), Rgba8::opaque(0, 0, 0))?;
            let stroke =
                Stroke::new(args.width.unwrap_or(2.0), color).map_err(|e| e.to_string())?;
            let merge = !args.object_drawing.unwrap_or(true);
            let mode = args.mode.as_deref().unwrap_or("line");
            let (shape, used) = if mode.eq_ignore_ascii_case("line") {
                let (Some(first), Some(last)) = (points.first(), points.last()) else {
                    return Err("a line needs at least two points".to_owned());
                };
                (
                    stroke_mode::line_shape(
                        *first,
                        *last,
                        args.constrain.unwrap_or(false),
                        stroke,
                        merge,
                    ),
                    StrokeStyle::Straight,
                )
            } else {
                let pencil = PencilMode::parse(mode).ok_or_else(|| {
                    format!("unknown mode {mode:?}, expected line, straighten, smooth or ink")
                })?;
                (
                    stroke_mode::pencil_shape(
                        pencil,
                        &points,
                        args.tolerance.unwrap_or(2.0),
                        stroke,
                        merge,
                    ),
                    pencil.style(),
                )
            };
            let shape = shape.ok_or("the points make no line (too few, repeated or not finite)")?;
            let scene = first_scene(state)?;
            let target = match args.layer.as_deref() {
                Some(text) => flare_tools::ops::Target::Layer(target_layer(state, Some(text))?),
                None => flare_tools::ops::Target::Default,
            };
            let plan = flare_tools::ops::draw_shapes(
                state.session.document(),
                scene,
                target,
                args.start.unwrap_or(state.playhead),
                Some(duration(args.duration)?),
                vec![shape],
                "Layer 1",
            )
            .map_err(|e| format!("cannot draw: {e}"))?;
            let elements: Vec<usize> = plan.placed.iter().map(|at| at.element).collect();
            let mut out = apply(state, plan.commands)?;
            out["layer"] = json!(plan.layer.as_uuid());
            out["elements"] = json!(elements);
            out["stroke_style"] = json!(used.name());
            out["object_drawing"] = json!(!merge);
            Ok(out)
        })
    }

    #[tool(
        description = "Draw a stick figure on six new layers of the first scene (Head, Body, Left arm, Right arm, Left leg, Right leg), each one drawing object, the limbs bent at elbow and knee, ready to animate; with `rig` true it is poseable instead: a symbol for each limb, one holding them, and a rig with a bone for each (angle limits at neck, back, shoulders, elbows, hips, knees) on one layer, for the rig tools and the Rigs panel. Position and size default to the middle of the stage and four fifths of its height. A size that cannot be drawn is refused and nothing changes. One undo step (needs write access)."
    )]
    fn add_stick_figure(&self, Parameters(args): Parameters<AddStickFigure>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let scene = first_scene(state)?;
            let stage = state.session.document().stage();
            let (w, h) = (f64::from(stage.width()), f64::from(stage.height()));
            let figure = StickFigure {
                x: args.x.unwrap_or(w / 2.0),
                top: args.top.unwrap_or(h * 0.1),
                height: args.height.unwrap_or(h * 0.8),
                line_width: args.line_width.unwrap_or(4.0),
                color: color_or(args.color.as_deref(), Rgba8::opaque(0, 0, 0))?,
                merged: !args.object_drawing.unwrap_or(true),
            };
            if args.rig.unwrap_or(false) {
                let placed = stick_figure::place_rigged(
                    state.session.document(),
                    scene,
                    args.start.unwrap_or(state.playhead),
                    &figure,
                    &stick_figure::RigNames::english(),
                )
                .map_err(|e| e.to_string())?;
                let mut out = apply(state, placed.commands)?;
                out["rigged"] = json!(true);
                out["symbol"] = json!(placed.symbol.as_uuid());
                out["layer"] = json!(placed.layer.as_uuid());
                out["bones"] = json!(placed.bones);
                out["limb_symbols"] = json!(
                    placed
                        .limbs
                        .iter()
                        .map(|id| *id.as_uuid())
                        .collect::<Vec<_>>()
                );
                return Ok(out);
            }
            let placed = stick_figure::place(
                state.session.document(),
                scene,
                args.start.unwrap_or(state.playhead),
                &figure,
                &stick_figure::PART_NAMES,
            )
            .map_err(|e| e.to_string())?;
            let mut out = apply(state, placed.commands)?;
            let layers: Vec<Value> = stick_figure::PART_NAMES
                .iter()
                .zip(&placed.layers)
                .map(|(name, id)| json!({ "part": name, "layer": id.as_uuid() }))
                .collect();
            out["layers"] = json!(layers);
            out["rigged"] = json!(false);
            Ok(out)
        })
    }
}
