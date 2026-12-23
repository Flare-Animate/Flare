//! `flare combine`: Combine Objects from the command line. The shapes of one keyframe are combined
//! by `flare_tools::combine`, the same function the desktop menu and the MCP server call.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use clap::Args;
use flare_tools::combine::{CombineOp, combine};
use flare_tools::ops::SpanRef;
use serde_json::{Value, json};

use crate::project;

/// Combine the shapes of a keyframe: union, intersect, punch or crop.
#[derive(Args)]
pub struct CombineArgs {
    pub path: PathBuf,
    /// The operation: union, intersect, punch or crop.
    #[arg(long)]
    pub op: String,
    /// The first frame of the keyframe holding the shapes.
    #[arg(long)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// The keyframe's elements to combine, counted from 0 at the bottom; repeat for each.
    #[arg(long = "element", required = true)]
    pub elements: Vec<usize>,
}

pub fn run(args: CombineArgs) -> Result<Value> {
    let op = CombineOp::parse(&args.op).ok_or_else(|| {
        anyhow!(
            "unknown operation {:?}, expected union, intersect, punch or crop",
            args.op
        )
    })?;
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
    let commands = combine(session.document(), scene, &targets, op)
        .map_err(|e| anyhow!("Combine Objects: {e}"))?;
    session.apply(commands)?;
    project::commit_session(&session, &args.path)?;
    Ok(
        json!({ "op": op.key(), "frame": args.at, "combined": args.elements.len(), "changed": true }),
    )
}
