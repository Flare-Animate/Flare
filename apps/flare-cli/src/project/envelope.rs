//! Envelope and Distort from the command line: the shapes of one keyframe are bent by one handle
//! moved, as the Free Transform modes do on the stage, in one undo step. The geometry is in
//! `flare_tools::envelope`; here the file, the handles and the refusals.

use super::*;
use anyhow::anyhow;
use flare_document::envelope::frame_of;
use flare_tools::envelope::{self as bend, BendError, Kind, Session};
use flare_tools::ops::SpanRef;
use glamx::DVec2;

/// What `flare envelope` and `flare distort` are asked: the keyframe's elements, and one handle
/// moved to a point.
pub struct BendRequest {
    pub kind: Kind,
    pub at: u32,
    pub layer: Option<uuid::Uuid>,
    pub elements: Vec<usize>,
    pub handle: usize,
    pub to: (f64, f64),
    pub taper: bool,
}

/// Bends the shapes `request` names and writes the project back.
pub fn bend_shapes(path: &Path, request: &BendRequest) -> Result<Value> {
    let verb = match request.kind {
        Kind::Envelope => "Envelope",
        Kind::Distort => "Distort",
    };
    let mut session = open(path)?;
    let (scene, layer) = first_scene_layer(&session, request.layer)?;
    let targets: Vec<SpanRef> = request
        .elements
        .iter()
        .map(|&element| SpanRef {
            layer,
            start: request.at,
            element,
        })
        .collect();
    let open = Session::open(session.document(), scene, &targets, request.kind)
        .map_err(|e| anyhow!("{verb}: {e}"))?;
    let to = DVec2::new(request.to.0, request.to.1);
    let mesh = match request.kind {
        Kind::Envelope => bend::envelope_mesh(&open.rest_mesh(), request.handle, to),
        Kind::Distort => {
            bend::distort_frame(&frame_of(&open.rest()), request.handle, to, request.taper)
                .map(|frame| bend::distort_mesh(&frame))
        }
    }
    .map_err(|e: BendError| anyhow!("{verb}: {e}"))?;
    let bent = open
        .bend(session.document(), scene, &mesh)
        .map_err(|e| anyhow!("{verb}: {e}"))?;
    session.apply(bent.commands)?;
    commit(&session, path)?;
    Ok(json!({
        "frame": request.at,
        "bent": request.elements.len(),
        "handle": request.handle,
        "fills_kept": bent.fills_kept,
        "changed": true,
    }))
}
