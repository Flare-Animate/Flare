//! The Eraser from the command line: a drag along stage points at one frame, in one undo step.

use anyhow::{Context, Result, anyhow};
use flare_core::{LayerId, ShapeId};
use flare_tools::eraser::{EraseMode, EraseRequest, TipShape, plan};
use glamx::DVec2;
use serde_json::{Value, json};
use std::path::Path;

use super::*;

/// What `flare erase` was asked.
pub struct EraseRequestArgs {
    pub mode: EraseMode,
    pub shape: TipShape,
    pub faucet: bool,
    pub points: Vec<(f64, f64)>,
    pub size: f64,
    pub frame: u32,
    pub layer: Option<uuid::Uuid>,
    pub selected: Vec<uuid::Uuid>,
}

/// Erases what `args` covers and writes the project back. Erasing nothing is an error, and the
/// file is left as it was.
pub fn erase(path: &Path, args: &EraseRequestArgs) -> Result<Value> {
    let mut session = open(path)?;
    let scene = session
        .document()
        .scenes()
        .first()
        .context("document has no scene")?
        .id();
    let request = EraseRequest {
        mode: args.mode,
        tip: args.shape,
        faucet: args.faucet,
        points: args.points.iter().map(|&(x, y)| DVec2::new(x, y)).collect(),
        size: args.size,
        frame: args.frame,
        layer: args.layer.map(LayerId::from_uuid),
        selected: args
            .selected
            .iter()
            .copied()
            .map(ShapeId::from_uuid)
            .collect(),
    };
    let commands = plan(session.document(), scene, &request).map_err(|e| anyhow!("Eraser: {e}"))?;
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(
        json!({ "mode": args.mode.name(), "faucet": args.faucet, "frame": args.frame, "erased": true }),
    )
}
