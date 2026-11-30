//! `flare stroke`: the Line tool and the Pencil's modes from the command line, and the list of
//! stroke styles. The shaping is `flare_tools::stroke_mode`, the same the desktop app and the MCP
//! server use; this parses arguments and prints.

use std::num::NonZeroU32;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use emath::Pos2;
use flare_document::Stroke;
use flare_tools::ops::{self, Target};
use flare_tools::stroke_mode::{self, PencilMode, StrokeStyle};
use serde_json::{Value, json};

use crate::project::{commit_session, first_scene_layer, open_session, rect_style};

#[derive(Subcommand)]
pub enum StrokeCommand {
    /// List the stroke styles (straight, smooth, ink, brush) and which tool and Pencil mode
    /// makes each.
    Modes,
    /// Draw a line into the first scene: with --mode line (the default) a straight line from the
    /// first point to the last, as the Line tool does; with straighten, smooth or ink a freehand
    /// drag through every point, as the Pencil does in that mode. One undo step.
    Line {
        path: PathBuf,
        /// A point of the drag, X Y; repeat for each, at least two.
        #[arg(long = "point", num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true, action = clap::ArgAction::Append)]
        points: Vec<f64>,
        /// line, straighten, smooth or ink.
        #[arg(long, default_value = "line")]
        mode: String,
        /// Hold a line to the nearest of eight directions, as Shift does.
        #[arg(long)]
        constrain: bool,
        /// How far a Pencil line may stray from the drag, in stage units.
        #[arg(long, default_value_t = 2.0)]
        tolerance: f32,
        #[arg(long, default_value = "000000")]
        color: String,
        #[arg(long, default_value_t = 2.0)]
        width: f64,
        #[arg(long, default_value_t = 0)]
        start: u32,
        #[arg(long, default_value_t = 1)]
        duration: u32,
        #[arg(long)]
        layer: Option<uuid::Uuid>,
        /// Merge Drawing instead of a drawing object (Object Drawing off).
        #[arg(long)]
        merge: bool,
    },
}

/// What each style is made by, for `modes`.
pub fn modes_report() -> Value {
    let made_by = |style: StrokeStyle| match style {
        StrokeStyle::Straight => "Line tool; Pencil in Straighten mode",
        StrokeStyle::Smooth => "Pencil in Smooth mode",
        StrokeStyle::Ink => "Pencil in Ink mode",
        StrokeStyle::Brush => "Brush tool",
    };
    let styles: Vec<Value> = StrokeStyle::ALL
        .into_iter()
        .map(|s| json!({ "style": s.name(), "made_by": made_by(s) }))
        .collect();
    let modes: Vec<Value> = PencilMode::ALL
        .into_iter()
        .map(|m| json!({ "pencil_mode": m.name(), "style": m.style().name() }))
        .collect();
    json!({ "styles": styles, "pencil_modes": modes, "default_pencil_mode": PencilMode::default().name() })
}

pub fn run(op: StrokeCommand) -> Result<Value> {
    match op {
        StrokeCommand::Modes => Ok(modes_report()),
        StrokeCommand::Line {
            path,
            points,
            mode,
            constrain,
            tolerance,
            color,
            width,
            start,
            duration,
            layer,
            merge,
        } => {
            if points.len() % 2 != 0 || points.len() < 4 {
                bail!("a line takes at least two --point X Y pairs");
            }
            let points: Vec<Pos2> = points
                .chunks(2)
                .map(|c| Pos2::new(c[0] as f32, c[1] as f32))
                .collect();
            let style = rect_style(&color, Some(&color), width, None)?;
            let (w, c) = style.stroke.context("a line needs a color")?;
            let stroke = Stroke::new(w, c)?;
            let (shape, used) = if mode.eq_ignore_ascii_case("line") {
                let (first, last) = (points[0], points[points.len() - 1]);
                (
                    stroke_mode::line_shape(first, last, constrain, stroke, merge),
                    StrokeStyle::Straight,
                )
            } else {
                let pencil = PencilMode::parse(&mode).with_context(|| {
                    format!("unknown mode {mode:?}, expected line, straighten, smooth or ink")
                })?;
                (
                    stroke_mode::pencil_shape(pencil, &points, tolerance, stroke, merge),
                    pencil.style(),
                )
            };
            let shape =
                shape.context("the points make no line (too few, repeated or not finite)")?;
            let mut session = open_session(&path)?;
            let (scene, target) = match layer {
                Some(id) => {
                    let (scene, layer) = first_scene_layer(&session, Some(id))?;
                    (scene, Target::Layer(layer))
                }
                None => (
                    session
                        .document()
                        .scenes()
                        .first()
                        .context("document has no scene")?
                        .id(),
                    Target::Default,
                ),
            };
            let duration = NonZeroU32::new(duration).context("duration must be at least 1")?;
            let plan = ops::draw_shapes(
                session.document(),
                scene,
                target,
                start,
                Some(duration),
                vec![shape],
                "Layer 1",
            )
            .context("cannot draw")?;
            let elements: Vec<usize> = plan.placed.iter().map(|at| at.element).collect();
            session.apply(plan.commands)?;
            commit_session(&session, &path)?;
            Ok(json!({
                "drawn": true,
                "stroke_style": used.name(),
                "object_drawing": !merge,
                "layer": plan.layer.as_uuid(),
                "elements": elements,
            }))
        }
    }
}
