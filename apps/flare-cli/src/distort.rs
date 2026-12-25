//! `flare distort`: Modify > Transform > Distort from the command line. One corner (or a side's
//! middle) of the frame is moved to a point and the keyframe's shapes are reshaped by it
//! (`flare_tools::envelope`).

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use serde_json::Value;

use crate::project;

/// Reshape a keyframe's shapes by one handle of their frame.
#[derive(Args)]
pub struct DistortArgs {
    pub path: PathBuf,
    /// The first frame of the keyframe holding the shapes.
    #[arg(long, default_value_t = 0)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// The keyframe's elements to reshape, counted from 0 at the bottom; repeat for each.
    #[arg(long = "element", required = true)]
    pub elements: Vec<usize>,
    /// The frame's handle to move: 0 to 3 the corners (clockwise from the top-left), 4 to 7 the
    /// middles of the top, right, bottom and left sides.
    #[arg(long, default_value_t = 0)]
    pub corner: usize,
    /// Where that handle goes, in stage units.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    pub to: Vec<f64>,
    /// A corner's neighbour along the move goes the other way by as much (a taper).
    #[arg(long)]
    pub taper: bool,
}

pub fn run(args: DistortArgs) -> Result<Value> {
    let to = (
        args.to.first().copied().unwrap_or(0.0),
        args.to.get(1).copied().unwrap_or(0.0),
    );
    project::bend_shapes(
        &args.path,
        &project::BendRequest {
            kind: flare_tools::envelope::Kind::Distort,
            at: args.at,
            layer: args.layer,
            elements: args.elements,
            handle: args.corner,
            to,
            taper: args.taper,
        },
    )
}
