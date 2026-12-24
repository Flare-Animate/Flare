//! Modify > Transform > Envelope and Distort for an agent: one handle of a keyframe's shapes is
//! moved and they bend by it, as one undo step (`flare_tools::envelope`, as the menu and
//! `flare envelope` / `flare distort` call).

use flare_document::envelope::frame_of;
use flare_tools::envelope::{self as bend, Session};
use flare_tools::ops::SpanRef;
use glamx::DVec2;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use crate::ops::{apply, first_scene, target_layer};
use crate::params_envelope::{DistortBend, EnvelopeBend};
use crate::server::{FlareServer, Outcome};

#[tool_router(router = envelope_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Modify > Transform > Envelope: move one of the 16 handles of a mesh laid over a keyframe's shapes (`index` 0 to 15, row by row from the top-left: the corners are 0, 3, 15 and 12, the others are the tangents of the sides and the inside) to (`x`, `y`), and the shapes bend by it. The shapes must be shapes or drawing objects, not symbols or bitmaps. One undo step."
    )]
    fn envelope_bend(&self, Parameters(a): Parameters<EnvelopeBend>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let targets = targets(layer, a.at, &a.elements);
            let open = Session::open(
                state.session.document(),
                scene,
                &targets,
                bend::Kind::Envelope,
            )
            .map_err(|e| format!("Envelope: {e}"))?;
            let mesh = bend::envelope_mesh(&open.rest_mesh(), a.index, DVec2::new(a.x, a.y))
                .map_err(|e| format!("Envelope: {e}"))?;
            let bent = open
                .bend(state.session.document(), scene, &mesh)
                .map_err(|e| format!("Envelope: {e}"))?;
            let revision = apply(state, bent.commands)?;
            Ok(json!({
                "revision": revision["revision"].clone(),
                "bent": a.elements.len(),
                "fills_kept": bent.fills_kept,
            }))
        })
    }

    #[tool(
        description = "Modify > Transform > Distort: move one handle of a keyframe's shapes' frame (`corner` 0 to 3 the corners clockwise from the top-left, 4 to 7 the middles of the top, right, bottom and left sides) to (`x`, `y`), and the shapes are reshaped by it. With `taper`, a corner's neighbour goes the other way by as much. Gradient and picture fills follow only while the frame stays a parallelogram; otherwise they stay where they were and `fills_kept` counts them. One undo step."
    )]
    fn distort_bend(&self, Parameters(a): Parameters<DistortBend>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let targets = targets(layer, a.at, &a.elements);
            let open = Session::open(
                state.session.document(),
                scene,
                &targets,
                bend::Kind::Distort,
            )
            .map_err(|e| format!("Distort: {e}"))?;
            let frame = bend::distort_frame(
                &frame_of(&open.rest()),
                a.corner,
                DVec2::new(a.x, a.y),
                a.taper,
            )
            .map_err(|e| format!("Distort: {e}"))?;
            let bent = open
                .bend(state.session.document(), scene, &bend::distort_mesh(&frame))
                .map_err(|e| format!("Distort: {e}"))?;
            let revision = apply(state, bent.commands)?;
            Ok(json!({
                "revision": revision["revision"].clone(),
                "bent": a.elements.len(),
                "exact": bent.fills_kept == 0,
                "fills_kept": bent.fills_kept,
            }))
        })
    }
}

fn targets(layer: flare_core::LayerId, at: u32, elements: &[usize]) -> Vec<SpanRef> {
    elements
        .iter()
        .map(|&element| SpanRef {
            layer,
            start: at,
            element,
        })
        .collect()
}
