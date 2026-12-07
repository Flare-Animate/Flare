//! `flare stick-figure`: a head, body, two arms and two legs, each on a layer of its own, ready
//! to animate (or, with `--rig`, a rigged figure the Rigs panel can pose). The figure is `flare_tools::stick_figure`, shared with the desktop app and the MCP
//! server.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Args;
use flare_tools::stick_figure::{self, StickFigure};
use serde_json::{Value, json};

use crate::project::{commit_session, open_session, rect_style};

/// Draw a stick figure on six new layers of the first scene, as Insert > Stick Figure does: one
/// undo step. The size or the position being unusable is an error and changes nothing.
#[derive(Args)]
pub struct StickFigureArgs {
    path: PathBuf,
    /// The middle of the figure, in stage units; defaults to the middle of the stage.
    #[arg(long, allow_negative_numbers = true)]
    x: Option<f64>,
    /// The top of the head; defaults to a tenth of the stage's height below its top.
    #[arg(long, allow_negative_numbers = true)]
    top: Option<f64>,
    /// How tall the figure is; defaults to four fifths of the stage's height.
    #[arg(long)]
    height: Option<f64>,
    #[arg(long, default_value_t = 4.0)]
    width: f64,
    #[arg(long, default_value = "000000")]
    color: String,
    /// The frame the figure starts at.
    #[arg(long, default_value_t = 0)]
    start: u32,
    /// Merge Drawing instead of drawing objects.
    #[arg(long)]
    merge: bool,
    /// Make it poseable: a symbol for each limb, one that holds them and a rig with a bone for
    /// each (angle limits at the neck, back, shoulders, elbows, hips and knees), on one layer.
    #[arg(long)]
    rig: bool,
}

pub fn run(args: StickFigureArgs) -> Result<Value> {
    let style = rect_style(&args.color, Some(&args.color), args.width, None)?;
    let (_, color) = style.stroke.context("a stick figure needs a color")?;
    let mut session = open_session(&args.path)?;
    let scene = session
        .document()
        .scenes()
        .first()
        .context("document has no scene")?
        .id();
    let stage = session.document().stage();
    let (w, h) = (f64::from(stage.width()), f64::from(stage.height()));
    let figure = StickFigure {
        x: args.x.unwrap_or(w / 2.0),
        top: args.top.unwrap_or(h * 0.1),
        height: args.height.unwrap_or(h * 0.8),
        line_width: args.width,
        color,
        merged: args.merge,
    };
    if args.rig {
        let placed = stick_figure::place_rigged(
            session.document(),
            scene,
            args.start,
            &figure,
            &stick_figure::RigNames::english(),
        )?;
        session.apply(placed.commands)?;
        commit_session(&session, &args.path)?;
        return Ok(json!({
            "drawn": true, "rigged": true, "symbol": placed.symbol.as_uuid(),
            "layer": placed.layer.as_uuid(), "bones": placed.bones,
            "limb_symbols": placed.limbs.iter().map(|id| *id.as_uuid()).collect::<Vec<_>>(),
            "object_drawing": !args.merge,
        }));
    }
    let placed = stick_figure::place(
        session.document(),
        scene,
        args.start,
        &figure,
        &stick_figure::PART_NAMES,
    )?;
    session.apply(placed.commands)?;
    commit_session(&session, &args.path)?;
    let layers: Vec<Value> = stick_figure::PART_NAMES
        .iter()
        .zip(&placed.layers)
        .map(|(name, id)| json!({ "part": name, "layer": id.as_uuid() }))
        .collect();
    Ok(json!({ "drawn": true, "rigged": false, "layers": layers, "object_drawing": !args.merge }))
}
