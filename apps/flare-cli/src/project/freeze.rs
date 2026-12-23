//! `flare freeze`: Modify > Timeline > Freeze Effects for Export (and, with `--unfreeze`, Unfreeze
//! Effects) from the command line, through `flare_runtime::freeze_effects` and
//! `unfreeze_effects`, the calls the desktop's menu makes.

use anyhow::{Context, Result, anyhow};
use clap::Args;
use flare_tools::freeze::FreezeTarget;
use serde_json::{Value, json};
use std::path::PathBuf;

use super::*;

/// What `flare freeze` takes.
#[derive(Args)]
pub struct FreezeArgs {
    pub path: PathBuf,
    /// The layer to freeze, from `add-layer` or `info`; repeat for more (default: the first).
    #[arg(long)]
    pub layer: Vec<uuid::Uuid>,
    /// The first frame, counting from 0; every keyframe it falls in is frozen.
    #[arg(long, default_value_t = 0)]
    pub frame: u32,
    /// The last frame (default: `--frame`).
    #[arg(long)]
    pub to: Option<u32>,
    /// Frozen pictures' pixels to a stage unit along each side, 1 to 4.
    #[arg(long, default_value_t = 1)]
    pub scale: u32,
    /// Put back the keyframes the frozen runs in these frames replaced.
    #[arg(long)]
    pub unfreeze: bool,
}

/// Freezes (or unfreezes) the chosen frames, as one undo step, and saves the project.
pub fn freeze(args: &FreezeArgs) -> Result<Value> {
    let mut session = open(&args.path)?;
    let document = session.document();
    let scene = document.scenes().first().context("document has no scene")?;
    let layers = scene.timeline().layers();
    let ids = if args.layer.is_empty() {
        vec![layers.first().context("the first scene has no layer")?.id()]
    } else {
        args.layer
            .iter()
            .map(|id| {
                layers
                    .iter()
                    .find(|l| l.id().as_uuid() == id)
                    .map(|l| l.id())
                    .with_context(|| format!("no layer {id} in the first scene"))
            })
            .collect::<Result<Vec<_>>>()?
    };
    let last = args.to.unwrap_or(args.frame);
    let targets: Vec<FreezeTarget> = ids
        .into_iter()
        .map(|layer| FreezeTarget {
            layer,
            first: args.frame,
            last,
        })
        .collect();
    let commands = if args.unfreeze {
        flare_runtime::unfreeze_effects(document, scene.id(), &targets)
            .map_err(|e| anyhow!("Unfreeze Effects: {e}"))?
    } else {
        flare_runtime::freeze_effects(document, scene.id(), &targets, args.scale, "Frozen")
            .map_err(|e| anyhow!("Freeze Effects for Export: {e}"))?
    };
    let scene_id = scene.id();
    session.apply(commands)?;
    commit(&session, &args.path)?;
    let frozen = session
        .document()
        .scenes()
        .iter()
        .find(|s| s.id() == scene_id)
        .map_or(0, |s| {
            s.timeline()
                .layers()
                .iter()
                .filter(|l| targets.iter().any(|t| t.layer == l.id()))
                .flat_map(|l| l.spans())
                .filter(|s| s.frozen().is_some())
                .count()
        });
    Ok(json!({
        "unfrozen": args.unfreeze,
        "frozen_keyframes": frozen,
        "bitmaps": session.document().bitmaps().len(),
    }))
}
