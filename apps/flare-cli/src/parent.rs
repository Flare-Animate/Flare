//! `flare parent`: layer parenting. A layer that follows another moves, turns, scales, slants
//! and mirrors with the symbol instance on it, tween included, and its own keyframes still move
//! it. The work is `flare_tools::layer_link`'s; this parses and prints.

use std::path::PathBuf;

use anyhow::{Result, bail};
use clap::Args;
use flare_core::LayerId;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Args)]
pub struct ParentArgs {
    pub path: PathBuf,
    /// The layer that follows (its id, from `flare info`).
    #[arg(long)]
    pub layer: Uuid,
    /// The layer to follow: the instance on it carries this layer along.
    #[arg(long, conflicts_with = "none")]
    pub to: Option<Uuid>,
    /// Follow no layer any more.
    #[arg(long)]
    pub none: bool,
    /// The frame whose pose the link starts from: nothing moves there when it is made.
    #[arg(long, default_value_t = 0)]
    pub frame: u32,
}

pub fn run(args: &ParentArgs) -> Result<Value> {
    if args.to.is_none() && !args.none {
        bail!("give --to <layer id> to follow a layer, or --none to stop following");
    }
    let mut session = crate::project::open_session(&args.path)?;
    let (scene, layer) = crate::project::first_scene_layer(&session, Some(args.layer))?;
    let to = args.to.map(LayerId::from_uuid);
    let commands =
        flare_tools::layer_link::follow(session.document(), scene, layer, to, args.frame)?;
    let changed = !commands.is_empty();
    if changed {
        session.apply(commands)?;
        crate::project::commit_session(&session, &args.path)?;
    }
    Ok(json!({
        "applied": "Parent",
        "layer": args.layer,
        "follows": args.to,
        "frame": args.frame,
        "changed": changed,
    }))
}
