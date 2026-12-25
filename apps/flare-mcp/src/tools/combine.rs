//! Combine Objects for an agent: Union, Intersect, Punch or Crop of the filled shapes of one
//! keyframe, as one undo step (`flare_tools::combine`, as the Modify menu and `flare combine` call).

use flare_tools::combine::{CombineOp, combine};
use flare_tools::ops::SpanRef;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};
use serde_json::json;

use crate::ops::{apply, first_scene, target_layer};
use crate::params_combine::CombineShapes;
use crate::server::{FlareServer, Outcome};

#[tool_router(router = combine_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Combine Objects: combine the filled shapes of one keyframe, as one undo step. `op` is union (one shape covering every area), intersect (the area they all share), punch (the top shape cut out of the shapes under it, which is removed) or crop (the shapes under the top one keep only what lies inside it, and the top is removed). `elements` are the keyframe's elements to combine, counted from 0 at the bottom; the highest is the top. Lines, bitmaps and text are refused, as is a combine that leaves no area."
    )]
    fn combine_shapes(&self, Parameters(a): Parameters<CombineShapes>) -> Outcome {
        let op = CombineOp::parse(&a.op)
            .ok_or_else(|| format!("op is union, intersect, punch or crop, not {:?}", a.op))?;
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
            let commands = combine(state.session.document(), scene, &targets, op)
                .map_err(|e| format!("Combine Objects: {e}"))?;
            let revision = apply(state, commands)?;
            Ok(json!({ "revision": revision["revision"].clone(), "op": op.key() }))
        })
    }
}
