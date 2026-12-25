//! `flare grow`: Expand Fill, Soften Fill Edges and Convert Lines to Fills from the command line.
//! The shapes of one keyframe are changed by `flare_tools::grow`, the same function the desktop
//! menu and the MCP server call.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use clap::Args;
use flare_tools::grow::{Grow, MAX_STEPS, grow_selection};
use flare_tools::ops::SpanRef;
use serde_json::{Value, json};

use crate::project;

/// Expand the fills of a keyframe's shapes, soften their edges, or turn their lines into fills.
#[derive(Args)]
pub struct GrowArgs {
    pub path: PathBuf,
    /// The operation: expand (the fill grows, or shrinks with --inset), soften (its edge becomes
    /// bands) or lines (each line becomes a filled outline of its width).
    #[arg(long)]
    pub op: String,
    /// The first frame of the keyframe holding the shapes.
    #[arg(long)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// The keyframe's elements to change, counted from 0 at the bottom; repeat for each.
    #[arg(long = "element", required = true)]
    pub elements: Vec<usize>,
    /// How far, in document units. Expand defaults to 4 and soften to 8.
    #[arg(long)]
    pub distance: Option<f64>,
    /// Shrink the fill (expand and soften) instead of growing it.
    #[arg(long)]
    pub inset: bool,
    /// The bands a soften makes, from 1 to 16; 4 by default.
    #[arg(long)]
    pub steps: Option<u32>,
}

pub fn run(args: GrowArgs) -> Result<Value> {
    let op = match args.op.as_str() {
        "expand" => Grow::Expand {
            distance: args.distance.unwrap_or(4.0),
            inset: args.inset,
        },
        "soften" => Grow::Soften {
            distance: args.distance.unwrap_or(8.0),
            steps: args.steps.unwrap_or(4),
            inset: args.inset,
        },
        "lines" => Grow::LinesToFills,
        other => {
            return Err(anyhow!(
                "unknown operation {other:?}, expected expand, soften or lines (steps up to {MAX_STEPS})"
            ));
        }
    };
    let mut session = project::open_session(&args.path)?;
    let (scene, layer) = project::first_scene_layer(&session, args.layer)?;
    let targets: Vec<SpanRef> = args
        .elements
        .iter()
        .map(|&element| SpanRef {
            layer,
            start: args.at,
            element,
        })
        .collect();
    let commands = grow_selection(session.document(), scene, &targets, op)
        .map_err(|e| anyhow!("Shape: {e}"))?;
    session.apply(commands)?;
    project::commit_session(&session, &args.path)?;
    Ok(json!({ "op": op.key(), "frame": args.at, "changed": args.elements.len() }))
}
