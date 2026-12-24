//! `flare smooth`: Modify > Shape > Smooth from the command line. The shapes of one keyframe are
//! softened by `flare_tools::smooth`, the same function the desktop menu and the MCP server call.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use clap::Args;
use flare_tools::ops::SpanRef;
use flare_tools::smooth::smooth_selection;
use serde_json::{Value, json};

use crate::project;

/// Smooth the outlines of a keyframe's shapes: small bumps go, and each outline comes out as few
/// curves that stay close to it.
#[derive(Args)]
pub struct SmoothArgs {
    pub path: PathBuf,
    /// The first frame of the keyframe holding the shapes.
    #[arg(long)]
    pub at: u32,
    /// The layer; without it, the first layer.
    #[arg(long)]
    pub layer: Option<uuid::Uuid>,
    /// The keyframe's elements to smooth, counted from 0 at the bottom; repeat for each.
    #[arg(long = "element", required = true)]
    pub elements: Vec<usize>,
}

pub fn run(args: SmoothArgs) -> Result<Value> {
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
    let commands = smooth_selection(session.document(), scene, &targets)
        .filter(|commands| !commands.is_empty())
        .ok_or_else(|| {
            anyhow!(
                "Smooth: no shape among those elements to smooth (text must be broken apart first)"
            )
        })?;
    session.apply(commands)?;
    project::commit_session(&session, &args.path)?;
    Ok(json!({ "frame": args.at, "smoothed": args.elements.len(), "changed": true }))
}
