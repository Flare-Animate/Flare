//! Freeze Effects for Export for an agent: keyframes with layer effects become pictures with the
//! effects drawn in, and bent ones plain shapes, so a SWF or Animate file keeps how they look;
//! unfreezing puts the keyframes back (`flare_runtime::freeze_effects`, as `flare freeze` and
//! the desktop's Modify > Timeline menu use).

use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::ops::{apply, first_scene, target_layer};
use crate::server::{FlareServer, Outcome};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Freeze {
    /// The ids of the layers to take (the first drawable layer when left out).
    #[serde(default)]
    pub layers: Vec<String>,
    /// The first frame, counting from 0; every keyframe it falls in is taken.
    #[serde(default)]
    pub frame: u32,
    /// The last frame (`frame` when left out).
    pub to: Option<u32>,
    /// Pixels to a stage unit of the frozen pictures, 1 to 4 (1 when left out).
    pub scale: Option<u32>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

impl Freeze {
    fn targets(
        &self,
        state: &crate::server::State,
    ) -> Result<Vec<flare_tools::freeze::FreezeTarget>, String> {
        let layers = if self.layers.is_empty() {
            vec![target_layer(state, None)?]
        } else {
            self.layers
                .iter()
                .map(|id| target_layer(state, Some(id)))
                .collect::<Result<Vec<_>, _>>()?
        };
        let last = self.to.unwrap_or(self.frame);
        Ok(layers
            .into_iter()
            .map(|layer| flare_tools::freeze::FreezeTarget {
                layer,
                first: self.frame,
                last,
            })
            .collect())
    }
}

#[tool_router(router = freeze_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Freeze Effects for Export: the keyframes the frames `frame` to `to` of `layers` fall in, when their layer has effects or they are bent by a deformer, become what a SWF or Animate file can hold: pictures with the effects drawn in (one keyframe for each frame of a tween that looks different), or plain shapes already bent, still vector. A tween leading into one is frozen too. The keyframes they replaced are kept, so unfreeze_effects puts them back; get_info shows each keyframe's `frozen`. Refused when nothing there has effects or a deformer. One undo step (needs write access)."
    )]
    fn freeze_effects(&self, Parameters(a): Parameters<Freeze>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let targets = a.targets(state)?;
            let commands = flare_runtime::freeze_effects(
                state.session.document(),
                scene,
                &targets,
                a.scale.unwrap_or(1),
                "Frozen",
            )
            .map_err(|e| e.to_string())?;
            apply(state, commands)
        })
    }

    #[tool(
        description = "Unfreeze Effects: every frozen run the frames `frame` to `to` of `layers` fall in gives way to the keyframes it replaced (tweens, effects and deformers as they were), and its pictures leave the library when nothing else shows them. Refused when none of those frames is frozen. One undo step (needs write access)."
    )]
    fn unfreeze_effects(&self, Parameters(a): Parameters<Freeze>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let targets = a.targets(state)?;
            let commands =
                flare_runtime::unfreeze_effects(state.session.document(), scene, &targets)
                    .map_err(|e| e.to_string())?;
            apply(state, commands)
        })
    }
}
