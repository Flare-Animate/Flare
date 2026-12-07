//! Moving a corner from the command line: take hold of the end or corner of merged drawing
//! nearest a stage point and move it to another, with every merged line joined there, as a drag
//! on it with the Selection tool does, in one undo step.

use anyhow::{Context, Result};
use flare_core::LayerId;
use flare_tools::reshape;
use glamx::DVec2;
use serde_json::{Value, json};
use std::path::Path;

use super::*;

/// What `flare move-corner` was asked.
pub struct MoveCornerRequest {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub tolerance: f64,
    pub frame: u32,
    pub layer: Option<uuid::Uuid>,
    /// Say which corner would be taken and change nothing.
    pub dry_run: bool,
}

/// Moves the corner `request` names and writes the project back.
pub fn move_corner(path: &Path, request: &MoveCornerRequest) -> Result<Value> {
    let mut session = open(path)?;
    let scene = session
        .document()
        .scenes()
        .first()
        .context("document has no scene")?
        .id();
    let from = DVec2::new(request.from.0, request.from.1);
    let to = DVec2::new(request.to.0, request.to.1);
    let layer = request.layer.map(LayerId::from_uuid);
    if request.dry_run {
        let tolerance = reshape::clamp_tolerance(request.tolerance);
        let grab = reshape::corner_at(
            session.document(),
            scene,
            request.frame,
            layer,
            from,
            tolerance,
        )
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Move corner: no merged line or shape has an end or corner within {tolerance} of ({}, {})",
                from.x,
                from.y
            )
        })?;
        return Ok(json!({ "corner": corner_json(&grab), "moved": false }));
    }
    let (grab, commands) = reshape::move_corner_near(
        session.document(),
        scene,
        request.frame,
        layer,
        from,
        to,
        request.tolerance,
    )
    .map_err(|e| anyhow::anyhow!("Move corner: {e}"))?;
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(json!({ "corner": corner_json(&grab), "moved": true }))
}

fn corner_json(grab: &reshape::CornerGrab) -> Value {
    json!({
        "layer": grab.at.layer.as_uuid(),
        "start": grab.at.start,
        "point": [grab.point.x, grab.point.y],
        "joined": grab.joined.iter().map(|(element, segment)| json!({ "element": element, "segment": segment })).collect::<Vec<_>>(),
    })
}
