//! Asset Warp's pins for an agent: place, drag or remove a pin on a shape or bitmap keyframe, as
//! one undo step (`flare_tools::warp`, as `flare warp` and the desktop tool call).

use flare_core::{DocumentPoint, SceneId};
use flare_tools::ops::SpanRef;
use flare_tools::warp;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::{Value, json};

use crate::ops::{apply, first_scene, target_layer};
use crate::params_warp::{AddPin, MovePin, RemovePin, WarpTarget};
use crate::server::{FlareServer, Outcome, State};

#[tool_router(router = warp_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Asset Warp: place a pin on a shape or bitmap keyframe, as one undo step. The pin is placed where it stands at `point`, so nothing moves until it is dragged with warp_move_pin; pins are numbered from 0 in the order placed. `point` must be within one element's size of the element. Refused for an element that cannot be warped, a point too far out, or a 65th pin."
    )]
    fn warp_add_pin(&self, Parameters(a): Parameters<AddPin>) -> Outcome {
        let point = point(a.point)?;
        self.write(a.target.expected_revision, |state| {
            edit(state, &a.target, |doc, scene, at| {
                warp::add_pin(doc, scene, &[at], point)
            })
        })
    }

    #[tool(
        description = "Asset Warp: drag pin N of a shape or bitmap keyframe to `to`, as one undo step. The point the pin was placed at stays where it was, so the element bends toward `to`. Refused when there is no such pin."
    )]
    fn warp_move_pin(&self, Parameters(a): Parameters<MovePin>) -> Outcome {
        let to = point(a.to)?;
        let pin = a.pin;
        self.write(a.target.expected_revision, |state| {
            edit(state, &a.target, |doc, scene, at| {
                warp::move_pin(doc, scene, &[at], pin, to)
            })
        })
    }

    #[tool(
        description = "Asset Warp: remove pin N from a shape or bitmap keyframe, as one undo step. An element left with no pins is straight again. Refused when there is no such pin."
    )]
    fn warp_remove_pin(&self, Parameters(a): Parameters<RemovePin>) -> Outcome {
        let pin = a.pin;
        self.write(a.target.expected_revision, |state| {
            edit(state, &a.target, |doc, scene, at| {
                warp::remove_pin(doc, scene, &[at], pin)
            })
        })
    }
}

fn point(xy: [f64; 2]) -> Result<DocumentPoint, String> {
    DocumentPoint::new(xy[0], xy[1]).map_err(|e| format!("Asset Warp: {e}"))
}

/// Makes the edit `make` names on the element `target` names and reports the new revision.
fn edit(
    state: &mut State,
    target: &WarpTarget,
    make: impl FnOnce(
        &flare_document::Document,
        SceneId,
        SpanRef,
    ) -> Result<Vec<flare_commands::Command>, warp::WarpToolError>,
) -> Result<Value, String> {
    let scene = first_scene(state)?;
    let layer = target_layer(state, target.layer.as_deref())?;
    let at = SpanRef {
        layer,
        start: target.at,
        element: target.element,
    };
    let commands =
        make(state.session.document(), scene, at).map_err(|e| format!("Asset Warp: {e}"))?;
    let revision = apply(state, commands)?;
    Ok(json!({ "revision": revision["revision"].clone(), "frame": target.at }))
}
