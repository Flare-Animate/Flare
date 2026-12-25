//! `flare envelope`: Modify > Transform > Envelope from the command line. One handle of the
//! mesh is moved to a point and the keyframe's shapes bend by it (`flare_tools::envelope`).

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use serde_json::Value;

use crate::project;

/// Bend a keyframe's shapes by one envelope handle.
#[derive(Args)]
pub struct EnvelopeArgs {
    pub path: PathBuf,
    /// The first frame of the keyframe holding the shapes.
    #[arg(long, default_value_t = 0)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// The keyframe's elements to bend, counted from 0 at the bottom; repeat for each.
    #[arg(long = "element", required = true)]
    pub elements: Vec<usize>,
    /// The control point to move, 0 to 15 row by row from the top-left: the corners are 0, 3, 15
    /// and 12, the others are the tangents of the sides and the inside.
    #[arg(long, default_value_t = 0)]
    pub index: usize,
    /// Where that point goes, in stage units.
    #[arg(long, num_args = 2, value_names = ["X", "Y"], allow_negative_numbers = true, required = true)]
    pub to: Vec<f64>,
}

pub fn run(args: EnvelopeArgs) -> Result<Value> {
    let to = (
        args.to.first().copied().unwrap_or(0.0),
        args.to.get(1).copied().unwrap_or(0.0),
    );
    project::bend_shapes(
        &args.path,
        &project::BendRequest {
            kind: flare_tools::envelope::Kind::Envelope,
            at: args.at,
            layer: args.layer,
            elements: args.elements,
            handle: args.index,
            to,
            taper: false,
        },
    )
}
