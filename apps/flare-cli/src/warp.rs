//! `flare warp`: the arguments of Asset Warp's pin commands, turned into the `project::warp_edit`
//! call that makes them.

use anyhow::{Result, anyhow};
use clap::{Args, Subcommand};
use flare_core::DocumentPoint;
use serde_json::Value;

use crate::project::{WarpAction, WarpTarget, warp_edit};

/// A shape's or bitmap's pins: place one, drag one, or take one away.
#[derive(Subcommand)]
pub enum WarpCommand {
    /// Place a pin where it stands at a stage point, so the element stays as it is until it is
    /// dragged. Pins are numbered from 0 in the order they were placed.
    #[command(name = "add-pin")]
    Add(AddPinArgs),
    /// Drag pin N to a stage point; the point it was placed at stays where it was.
    #[command(name = "move-pin")]
    Move(MovePinArgs),
    /// Take pin N away; an element left with no pins is straight again.
    #[command(name = "remove-pin")]
    Remove(RemovePinArgs),
}

/// Which element: the keyframe at `--at`, its layer and its element.
#[derive(Args)]
pub struct Target {
    pub path: std::path::PathBuf,
    /// The first frame of the keyframe holding the element.
    #[arg(long)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// Which of the keyframe's elements, counted from 0 at the bottom.
    #[arg(long, default_value_t = 0)]
    pub element: usize,
}

#[derive(Args)]
pub struct AddPinArgs {
    #[command(flatten)]
    pub target: Target,
    /// Where the pin is, on the stage: X and Y in document units.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    pub point: Vec<f64>,
}

#[derive(Args)]
pub struct MovePinArgs {
    #[command(flatten)]
    pub target: Target,
    /// The pin to drag, counted from 0.
    #[arg(long)]
    pub pin: usize,
    /// Where the pin goes, on the stage: X and Y in document units.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    pub to: Vec<f64>,
}

#[derive(Args)]
pub struct RemovePinArgs {
    #[command(flatten)]
    pub target: Target,
    /// The pin to take away, counted from 0.
    #[arg(long)]
    pub pin: usize,
}

pub fn run(op: WarpCommand) -> Result<Value> {
    let (target, action) = match op {
        WarpCommand::Add(args) => (args.target, WarpAction::Add(stage_point(&args.point)?)),
        WarpCommand::Move(args) => (
            args.target,
            WarpAction::Move {
                pin: args.pin,
                to: stage_point(&args.to)?,
            },
        ),
        WarpCommand::Remove(args) => (args.target, WarpAction::Remove { pin: args.pin }),
    };
    warp_edit(
        &WarpTarget {
            path: target.path,
            at: target.at,
            layer: target.layer,
            element: target.element,
        },
        &action,
    )
}

/// The point two numbers name, refused when either is not a number.
fn stage_point(xy: &[f64]) -> Result<DocumentPoint> {
    let (x, y) = (xy.first().copied(), xy.get(1).copied());
    match (x, y) {
        (Some(x), Some(y)) => DocumentPoint::new(x, y).map_err(|e| anyhow!("Asset Warp: {e}")),
        _ => Err(anyhow!("Asset Warp: a point is an X and a Y")),
    }
}
