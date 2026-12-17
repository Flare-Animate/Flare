//! `flare erase`: the Eraser as a drag along stage points, in one of Animate's modes or as
//! Faucet. The arguments become the `flare_tools::eraser::EraseRequest` the project runs.

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Args;
use flare_tools::eraser::{EraseMode, TipShape};
use serde_json::Value;

use crate::project;

/// What `flare erase` is asked.
#[derive(Args)]
pub struct EraseArgs {
    path: PathBuf,
    /// normal, fills, lines, selected-fills (with --selected) or inside (the fill under the
    /// first point only).
    #[arg(long, default_value = "normal")]
    mode: String,
    /// round or square.
    #[arg(long, default_value = "round")]
    shape: String,
    /// Faucet: delete the part of the shape under the first point (its line, else its fill; a
    /// one-part shape whole).
    #[arg(long)]
    faucet: bool,
    /// A point on the stage; repeat for the path the tip travels.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true, action = clap::ArgAction::Append)]
    point: Vec<f64>,
    /// How wide the tip is, in stage units, 1 to 400.
    #[arg(long, default_value_t = 20.0)]
    size: f64,
    #[arg(long, default_value_t = 0)]
    frame: u32,
    /// Only the shapes on this layer (or in this folder); without it, every shown, unlocked one.
    #[arg(long)]
    layer: Option<uuid::Uuid>,
    /// A shape (its id) whose fill selected-fills takes; repeat for more.
    #[arg(long)]
    selected: Vec<uuid::Uuid>,
}

/// Erases what `args` asks for.
pub fn run(args: EraseArgs) -> Result<Value> {
    let Some(mode) = EraseMode::parse(&args.mode) else {
        bail!(
            "Eraser: no mode '{}'; normal, fills, lines, selected-fills or inside",
            args.mode
        );
    };
    let Some(shape) = TipShape::parse(&args.shape) else {
        bail!("Eraser: no shape '{}'; round or square", args.shape);
    };
    project::erase(
        &args.path,
        &project::EraseRequestArgs {
            mode,
            shape,
            faucet: args.faucet,
            points: args
                .point
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[x, y]| (x, y))
                .collect(),
            size: args.size,
            frame: args.frame,
            layer: args.layer,
            selected: args.selected,
        },
    )
}
