//! Modify > Shape > Smooth for an agent: the shapes of one keyframe are softened into few curves,
//! as one undo step (`flare_tools::smooth`, as the Modify menu and `flare smooth` call).

use flare_tools::ops::SpanRef;
use flare_tools::smooth::smooth_selection;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use crate::ops::{apply, first_scene, target_layer};
use crate::params_smooth::SmoothShapes;
use crate::server::{FlareServer, Outcome};

#[tool_router(router = smooth_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Modify > Shape > Smooth: soften the outlines of the shapes in one keyframe, so small bumps go and each outline comes out as few curves that stay close to it; sharp corners stay sharp. `elements` are the keyframe's elements to smooth, counted from 0 at the bottom. Text must be broken apart first. One undo step."
    )]
    fn smooth_shapes(&self, Parameters(a): Parameters<SmoothShapes>) -> Outcome {
        self.write(a.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, a.layer.as_deref())?;
            let targets: Vec<SpanRef> = a
                .elements
                .iter()
                .map(|&element| SpanRef {
                    layer,
                    start: a.at,
                    element,
                })
                .collect();
            let commands = smooth_selection(state.session.document(), scene, &targets)
                .filter(|commands| !commands.is_empty())
                .ok_or("Smooth: no shape among those elements to smooth (text must be broken apart first)")?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "smoothed": a.elements.len() }))
        })
    }
}
