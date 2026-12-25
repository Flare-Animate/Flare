//! Tools that work on layers and frames.

use flare_commands::layers;
use flare_editor::frames;
use rmcp::{handler::server::wrapper::Parameters, tool, tool_router};

use crate::ops::{apply, first_scene, target_layer};
use crate::params_timeline::{FrameOp, FrameOperation, LayerOp, LayerOperation};
use crate::server::{FlareServer, Outcome};

#[tool_router(router = timeline_tools, vis = "pub(super)")]
impl FlareServer {
    #[tool(
        description = "Insert or remove frames and keyframes on a layer, move or copy a run of frames, copy what one frame shows onto a run of frames in the same place (copy_drawing), mark keyframes with a color in the timeline, or put a motion or shape tween on a keyframe or take it off (needs write access)."
    )]
    fn frame_operation(&self, Parameters(args): Parameters<FrameOp>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer_id = target_layer(state, args.layer.as_deref())?;
            let onto_id = match args.onto.as_deref() {
                Some(onto) => target_layer(state, Some(onto))?,
                None => layer_id,
            };
            let layers = state
                .session
                .document()
                .scenes()
                .first()
                .map(|s| s.timeline().layers())
                .unwrap_or_default();
            let find = |id| layers.iter().find(|l| l.id() == id);
            let layer = find(layer_id).ok_or("layer disappeared")?;
            let at = args.at;
            if let FrameOperation::CopyDrawing = args.operation {
                let dest = args
                    .dest
                    .ok_or("copy_drawing needs `dest`, the first frame it goes onto")?;
                let to = args.to.unwrap_or(dest);
                let document = state.session.document();
                let items = flare_tools::ops::copy_frame(document, scene, layer_id, at);
                if items.is_empty() {
                    return Err(format!("frame {at} of this layer shows nothing to copy"));
                }
                let plan = flare_tools::ops::paste_into_frames(
                    document,
                    scene,
                    flare_tools::drawing::Target::Layer(onto_id),
                    &items,
                    (dest, to),
                    glamx::DVec2::ZERO,
                    "Layer 1",
                )
                .map_err(|e| format!("cannot copy it onto frames {dest} to {to}: {e}"))?;
                let copies = plan.placed.len();
                let mut out = apply(state, plan.commands)?;
                out["copies"] = serde_json::json!(copies);
                return Ok(out);
            }
            if let FrameOperation::MotionTween
            | FrameOperation::ShapeTween
            | FrameOperation::RemoveTween = args.operation
            {
                let start = layer
                    .span_at(at)
                    .map(flare_document::FrameSpan::start)
                    .ok_or_else(|| format!("there is no keyframe at frame {at} of this layer"))?;
                let span = flare_tools::ops::SpanRef {
                    layer: layer_id,
                    start,
                    element: 0,
                };
                return tween(state, scene, span, args.operation);
            }
            let commands = match args.operation {
                FrameOperation::MoveKeyframe => {
                    let to = args
                        .to
                        .ok_or("move_keyframe needs `to`, the frame it goes to")?;
                    let start = layer
                        .span_at(at)
                        .map(flare_document::FrameSpan::start)
                        .ok_or_else(|| {
                            format!("there is no keyframe at frame {at} of this layer")
                        })?;
                    let onto = find(onto_id).ok_or("layer disappeared")?;
                    frames::drop_span(scene, layer, start, onto, to)
                }
                FrameOperation::MoveFrames | FrameOperation::CopyFrames => {
                    let to = args
                        .to
                        .ok_or("move_frames and copy_frames need `to`, the last frame")?;
                    let dest = args
                        .dest
                        .ok_or("move_frames and copy_frames need `dest`, where the frames go")?;
                    let how = match args.operation {
                        FrameOperation::CopyFrames => frames::FramePlacement::Copy,
                        _ => frames::FramePlacement::Move,
                    };
                    let onto = find(onto_id).ok_or("layer disappeared")?;
                    frames::place_frames(scene, layer, (at, to), onto, dest, how)
                }
                FrameOperation::RemoveFrames => {
                    let to = args.to.ok_or("remove_frames needs `to`, the last frame")?;
                    frames::remove_frames(scene, layer, at, to)
                }
                FrameOperation::ReverseFrames => {
                    let to = args.to.ok_or("reverse_frames needs `to`, the last frame")?;
                    Some(
                        frames::reverse_frames(scene, layer, at, to)
                            .map_err(|refusal| format!("cannot reverse those frames: {refusal}"))?,
                    )
                }
                FrameOperation::InsertFrame => match args.to {
                    Some(to) => frames::insert_frames(scene, layer, at, to),
                    None => frames::insert_frame(scene, layer, at),
                },
                FrameOperation::RemoveFrame => frames::remove_frame(scene, layer, at),
                FrameOperation::InsertKeyframe => match args.to {
                    Some(to) => frames::insert_keyframes(scene, layer, at, to),
                    None => frames::insert_keyframe(scene, layer, at),
                },
                FrameOperation::InsertBlankKeyframe => {
                    frames::insert_blank_keyframe(scene, layer, at)
                }
                FrameOperation::ClearKeyframe => match args.to {
                    Some(to) => frames::clear_keyframes(scene, layer, at, to),
                    None => frames::clear_keyframe(scene, layer, at),
                },
                FrameOperation::CopyDrawing
                | FrameOperation::MotionTween
                | FrameOperation::ShapeTween
                | FrameOperation::RemoveTween => None,
                FrameOperation::MarkKeyframe => {
                    let text = args.mark.as_deref().ok_or(
                        "mark_keyframe needs `mark`: a color name, an RRGGBB hex, or none",
                    )?;
                    let mark = flare_document::parse_keyframe_mark(text).ok_or_else(|| {
                        format!("{text:?} is not a keyframe mark: give red, orange, yellow, green, cyan, blue, purple, pink, an RRGGBB hex, or none")
                    })?;
                    let to = args.to.unwrap_or(at);
                    frames::mark_keyframes(scene, layer, at, to, mark).ok_or_else(|| {
                        format!("no keyframe in frames {at} to {to} of this layer would change: there is none, or each is marked that way already")
                    })?
                    .into()
                }
            }
            .ok_or_else(|| {
                format!(
                    "{:?} does not apply at frame {at} of this layer",
                    args.operation
                )
            })?;
            apply(state, commands)
        })
    }

    #[tool(
        description = "Rename, show/hide, lock/unlock, reorder or delete a layer (needs write access)."
    )]
    fn layer_operation(&self, Parameters(args): Parameters<LayerOp>) -> Outcome {
        self.write(args.expected_revision, |state| {
            let scene = first_scene(state)?;
            let layer = target_layer(state, args.layer.as_deref())?;
            let named = |id: Option<&str>| id.map(|id| target_layer(state, Some(id))).transpose();
            let (before, folder) = (
                named(args.before.as_deref())?,
                named(args.folder.as_deref())?,
            );
            let document = state.session.document();
            let commands = match args.operation {
                LayerOperation::Rename => {
                    let name = args.name.as_deref().ok_or("name is required")?;
                    layers::rename(scene, layer, name).map_err(|e| e.to_string())?
                }
                LayerOperation::Delete => {
                    layers::delete(document, scene, layer).map_err(|e| e.to_string())?
                }
                LayerOperation::Hide => layers::set_visible(scene, layer, false),
                LayerOperation::Show => layers::set_visible(scene, layer, true),
                LayerOperation::Lock => layers::set_locked(scene, layer, true),
                LayerOperation::Unlock => layers::set_locked(scene, layer, false),
                LayerOperation::MoveUp => {
                    layers::move_by(document, scene, layer, -1).map_err(|e| e.to_string())?
                }
                LayerOperation::MoveDown => {
                    layers::move_by(document, scene, layer, 1).map_err(|e| e.to_string())?
                }
                LayerOperation::Move => {
                    let commands = layers::move_to(document, scene, layer, before, folder)
                        .map_err(|e| e.to_string())?;
                    if commands.is_empty() {
                        return Err("the layer is already there".into());
                    }
                    commands
                }
            };
            apply(state, commands)
        })
    }
}

/// A motion tween (made as the editor's Create Motion Tween makes it), a shape tween, or none, on
/// the keyframe `span`.
fn tween(
    state: &mut crate::server::State,
    scene: flare_core::SceneId,
    span: flare_tools::ops::SpanRef,
    operation: FrameOperation,
) -> Result<serde_json::Value, String> {
    use flare_document::Tween;
    let document = state.session.document();
    if let FrameOperation::MotionTween = operation {
        let name = flare_tools::library::free_symbol_name(document, |n| format!("Symbol {n}"));
        let made = flare_tools::ops::create_motion_tween(document, scene, span, &name)
            .map_err(|refusal| format!("cannot create the motion tween: {refusal}"))?;
        let mut out = apply(state, made.commands)?;
        out["frames"] = serde_json::json!(made.frames);
        out["symbol"] = serde_json::json!(made.symbol.map(|id| *id.as_uuid()));
        return Ok(out);
    }
    let kind = match operation {
        FrameOperation::ShapeTween => Tween::Shape,
        _ => Tween::None,
    };
    let commands = flare_tools::ops::set_tween(document, scene, span, kind).ok_or(
        "the tween does not apply: a shape tween needs a shape, and nothing may already be set that way",
    )?;
    apply(state, commands)
}
