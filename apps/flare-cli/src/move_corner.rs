//! `flare move-corner`: the arguments, turned into the `project::MoveCornerRequest` the reshape in
//! `project` runs.

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use serde_json::Value;

use crate::project;

/// What `flare move-corner` is asked.
#[derive(Args)]
pub struct MoveCornerArgs {
    path: PathBuf,
    /// Where the corner is taken hold of, on the stage: the end or corner of merged drawing
    /// nearest it.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    from: Vec<f64>,
    /// Where the corner goes; every merged line that meets it there goes with it.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    to: Vec<f64>,
    /// How far from a corner a grab still takes hold of it, in stage units, 0 to 100.
    #[arg(long, default_value_t = flare_tools::reshape::DEFAULT_TOLERANCE)]
    tolerance: f64,
    #[arg(long, default_value_t = 0)]
    frame: u32,
    /// Only the shapes on this layer; without it, those on every unlocked layer.
    #[arg(long)]
    layer: Option<uuid::Uuid>,
    /// Say which corner would be taken, and what is joined to it, and change nothing.
    #[arg(long)]
    dry_run: bool,
}

/// Moves what `args` asks for.
pub fn run(args: MoveCornerArgs) -> Result<Value> {
    let pair = |v: &[f64]| {
        (
            v.first().copied().unwrap_or(0.0),
            v.get(1).copied().unwrap_or(0.0),
        )
    };
    project::move_corner(
        &args.path,
        &project::MoveCornerRequest {
            from: pair(&args.from),
            to: pair(&args.to),
            tolerance: args.tolerance,
            frame: args.frame,
            layer: args.layer,
            dry_run: args.dry_run,
        },
    )
}
