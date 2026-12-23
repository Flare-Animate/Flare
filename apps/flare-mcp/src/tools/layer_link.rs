//! Layer parenting for an agent: a layer follows the symbol instance on another layer, as a hand
//! follows an arm (`flare_tools::layer_link`, as `flare parent` and the timeline use).

use flare_core::LayerId;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::ops::{apply, first_scene, target_layer};
use crate::server::{FlareServer, Outcome};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetLayerParent {
    /// The id of the layer that follows.
    pub layer: String,
    /// The id of the layer to follow; leave it out to follow no layer.
    pub parent: Option<String>,
    /// The frame whose pose the link starts from (0 when left out): nothing moves there.
    #[serde(default)]
    pub frame: u32,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[tool_router(router = layer_link_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Layer parenting: make `layer` follow the symbol instance on the layer `parent` (or follow none when `parent` is left out), as one undo step. The follower moves, turns, scales, slants and mirrors with that instance, tween included, and still moves on its own keyframes; nothing moves when the link is made. The parent layer must show a symbol instance at `frame`. get_info lists each layer's `follows` (needs write access)."
    )]
    fn set_layer_parent(&self, Parameters(a): Parameters<SetLayerParent>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, Some(&a.layer))?;
            let parent: Option<LayerId> = a
                .parent
                .as_deref()
                .map(|id| target_layer(state, Some(id)))
                .transpose()?;
            let commands = flare_tools::layer_link::follow(
                state.session.document(),
                scene,
                layer,
                parent,
                a.frame,
            )
            .map_err(|e| e.to_string())?;
            if commands.is_empty() {
                return Ok(json!({ "revision": state.session.revision(), "unchanged": true }));
            }
            apply(state, commands)
        })
    }
}
