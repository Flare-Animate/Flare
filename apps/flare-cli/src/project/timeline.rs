//! Frame and layer operations.

use anyhow::{Context, Result};
use flare_commands::layers;
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

use super::depth::{LayerDepthArgs, layer_depth};
use super::*;

/// Timeline frame operations, shared with the desktop UI through `flare_editor::frames`.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum FrameOperation {
    /// Lengthen the keyframe at `--at` by a frame; with `--to`, F5 on selected frames: the layer
    /// reaches `--to` when it ends before it, otherwise as many frames as `--at` to `--to` go in.
    InsertFrame,
    RemoveFrame,
    /// Take the frames from `--at` to `--to` out, moving what follows left (Cut Frames, without
    /// the clipboard).
    RemoveFrames,
    /// Reverse the keyframes from `--at` to `--to`; they must lie wholly inside it.
    ReverseFrames,
    /// Make `--at` a keyframe; with `--to`, every frame from `--at` to `--to` (F6 on selected
    /// frames).
    InsertKeyframe,
    InsertBlankKeyframe,
    /// Clear the keyframe at `--at`; with `--to`, every keyframe that starts from `--at` to `--to`
    /// (Shift+F6 on selected frames).
    ClearKeyframe,
    /// Tween the instance in the span at the frame toward the next span's.
    MotionTween,
    /// Turn the shape in the span at the frame into the next span's shape.
    ShapeTween,
    /// Take the tween off the span at the frame.
    RemoveTween,
    /// Set the easing (`--ease`, -100 to 100) of the span's tween.
    SetEase,
    /// Move the keyframe holding `--at` so it starts at `--to`, on `--onto` (default: the same
    /// layer), replacing the frames it lands on and leaving its old frames empty.
    MoveKeyframe,
    /// Move the frames from `--at` to `--to`, keyframes and the gaps between them, so they start
    /// at `--dest`, on `--onto` (default: the same layer), replacing the frames they land on and
    /// leaving theirs empty.
    MoveFrames,
    /// Copy the frames from `--at` to `--to` so the copy starts at `--dest`, on `--onto`
    /// (default: the same layer), replacing the frames it lands on.
    CopyFrames,
    /// Copy everything on frame `--at` onto every frame from `--dest` to `--to`, on `--onto`
    /// (default: the same layer), each copy in the same place on the stage, as copying on the
    /// stage and pasting onto frames chosen in the timeline does.
    CopyDrawing,
    /// Mark every keyframe with a frame from `--at` to `--to` (default: the keyframe holding
    /// `--at`) with `--mark` in the timeline.
    MarkKeyframe,
}

/// Where a frame operation applies, from the `frame` command's options.
#[derive(Clone, Copy, Debug)]
pub struct FrameArgs<'a> {
    pub at: u32,
    pub to: Option<u32>,
    pub dest: Option<u32>,
    pub layer: Option<Uuid>,
    pub ease: Option<i8>,
    pub onto: Option<Uuid>,
    pub mark: Option<&'a str>,
}

pub fn frame_op(path: &Path, op: FrameOperation, args: FrameArgs<'_>) -> Result<Value> {
    use flare_editor::frames;
    use flare_tools::ops::{self, SpanRef};
    let FrameArgs {
        at,
        to,
        dest,
        layer,
        ease,
        onto,
        mark,
    } = args;
    let mut session = open(path)?;
    let (scene, layer_id) = target_layer(&session, layer)?;
    if let FrameOperation::MarkKeyframe = op {
        return mark_keyframe(
            &mut session,
            path,
            (scene, layer_id),
            (at, to.unwrap_or(at)),
            mark,
        );
    }
    if let FrameOperation::CopyDrawing = op {
        let dest = dest.context("copy-drawing needs --dest, the first frame it goes onto")?;
        let to = to.unwrap_or(dest);
        let onto = match onto {
            Some(id) => target_layer(&session, Some(id))?.1,
            None => layer_id,
        };
        let document = session.document();
        let items = ops::copy_frame(document, scene, layer_id, at);
        if items.is_empty() {
            anyhow::bail!("frame {at} of this layer shows nothing to copy");
        }
        let target = flare_tools::drawing::Target::Layer(onto);
        let plan = ops::paste_into_frames(
            document,
            scene,
            target,
            &items,
            (dest, to),
            glamx::DVec2::ZERO,
            "Layer 1",
        )
        .map_err(|e| anyhow::anyhow!("cannot copy it onto frames {dest} to {to}: {e}"))?;
        session.apply(plan.commands)?;
        commit(&session, path)?;
        return Ok(
            json!({ "applied": "CopyDrawing", "from": dest, "to": to, "copies": plan.placed.len() }),
        );
    }
    if let FrameOperation::MoveFrames | FrameOperation::CopyFrames = op {
        let to = to.context("move-frames and copy-frames need --to, the last frame to take")?;
        let dest = dest.context("move-frames and copy-frames need --dest, where the frames go")?;
        let onto_id = match onto {
            Some(id) => target_layer(&session, Some(id))?.1,
            None => layer_id,
        };
        let layers = session
            .document()
            .scenes()
            .first()
            .map(|s| s.timeline().layers())
            .unwrap_or_default();
        let find = |id| layers.iter().find(|l| l.id() == id);
        let how = match op {
            FrameOperation::CopyFrames => frames::FramePlacement::Copy,
            _ => frames::FramePlacement::Move,
        };
        let from = find(layer_id).context("layer disappeared")?;
        let onto = find(onto_id).context("layer disappeared")?;
        let commands = frames::place_frames(scene, from, (at, to), onto, dest, how).with_context(|| {
            format!("{op:?} does not apply: frames {at} to {to} hold no keyframe, they would not move, the layer is a folder, or they would run past the last frame")
        })?;
        session.apply(commands)?;
        commit(&session, path)?;
        return Ok(json!({ "applied": format!("{op:?}"), "frame": dest }));
    }
    if let FrameOperation::MoveKeyframe = op {
        let to = to.context("move-keyframe needs --to, the frame the keyframe goes to")?;
        let onto_id = match onto {
            Some(id) => target_layer(&session, Some(id))?.1,
            None => layer_id,
        };
        let layers = session
            .document()
            .scenes()
            .first()
            .map(|s| s.timeline().layers())
            .unwrap_or_default();
        let find = |id| layers.iter().find(|l| l.id() == id);
        let from = find(layer_id).context("layer disappeared")?;
        let start = from
            .span_at(at)
            .map(flare_document::FrameSpan::start)
            .with_context(|| format!("there is no keyframe at frame {at} of this layer"))?;
        let commands = frames::drop_span(scene, from, start, find(onto_id).context("layer disappeared")?, to)
            .context("the keyframe cannot go there: it is there already, the layer is a folder, or it would run past the last frame")?;
        session.apply(commands)?;
        commit(&session, path)?;
        return Ok(json!({ "applied": format!("{op:?}"), "frame": to }));
    }
    if let FrameOperation::MotionTween = op {
        // As the editor's Create Motion Tween: a drawing becomes a symbol first, and a one-frame
        // keyframe gets a second to move over.
        let document = session.document();
        let start = document
            .scenes()
            .first()
            .and_then(|s| s.timeline().layers().iter().find(|l| l.id() == layer_id))
            .and_then(|l| l.span_at(at))
            .map(flare_document::FrameSpan::start)
            .with_context(|| format!("there is no keyframe at frame {at} of this layer"))?;
        let span = SpanRef {
            layer: layer_id,
            start,
            element: 0,
        };
        let name = flare_tools::library::free_symbol_name(document, |n| format!("Symbol {n}"));
        let made = ops::create_motion_tween(document, scene, span, &name)
            .map_err(|refusal| anyhow::anyhow!("cannot create the motion tween: {refusal}"))?;
        session.apply(made.commands)?;
        commit(&session, path)?;
        let symbol = made.symbol.map(|id| *id.as_uuid());
        return Ok(json!({
            "applied": format!("{op:?}"),
            "frame": start,
            "frames": made.frames,
            "symbol": symbol,
        }));
    }
    if let FrameOperation::ShapeTween | FrameOperation::RemoveTween | FrameOperation::SetEase = op {
        let document = session.document();
        let start = document
            .scenes()
            .first()
            .and_then(|s| s.timeline().layers().iter().find(|l| l.id() == layer_id))
            .and_then(|l| l.span_at(at))
            .map(flare_document::FrameSpan::start)
            .with_context(|| format!("there is no span at frame {at} of this layer"))?;
        let span = SpanRef {
            layer: layer_id,
            start,
            element: 0,
        };
        let commands = match op {
            FrameOperation::ShapeTween => {
                ops::set_tween(document, scene, span, flare_document::Tween::Shape)
            }
            FrameOperation::RemoveTween => {
                ops::set_tween(document, scene, span, flare_document::Tween::None)
            }
            _ => {
                let ease = ease.context("set-ease needs --ease, from -100 to 100")?;
                ops::set_ease(document, scene, span, ease)
            }
        }
        .with_context(|| {
            format!("{op:?} does not apply: a shape tween needs a shape, and nothing may already be set that way")
        })?;
        session.apply(commands)?;
        commit(&session, path)?;
        return Ok(json!({ "applied": format!("{op:?}"), "frame": at }));
    }
    let layer = session
        .document()
        .scenes()
        .first()
        .and_then(|s| s.timeline().layers().iter().find(|l| l.id() == layer_id))
        .context("layer disappeared")?;
    let commands = match op {
        FrameOperation::RemoveFrames => {
            let to = to.context("remove-frames needs --to, the last frame to take out")?;
            frames::remove_frames(scene, layer, at, to)
        }
        FrameOperation::ReverseFrames => {
            let to = to.context("reverse-frames needs --to, the last frame of the range")?;
            Some(
                frames::reverse_frames(scene, layer, at, to)
                    .map_err(|refusal| anyhow::anyhow!("cannot reverse those frames: {refusal}"))?,
            )
        }
        FrameOperation::InsertFrame => match to {
            Some(to) => frames::insert_frames(scene, layer, at, to),
            None => frames::insert_frame(scene, layer, at),
        },
        FrameOperation::RemoveFrame => frames::remove_frame(scene, layer, at),
        FrameOperation::InsertKeyframe => match to {
            Some(to) => frames::insert_keyframes(scene, layer, at, to),
            None => frames::insert_keyframe(scene, layer, at),
        },
        FrameOperation::InsertBlankKeyframe => frames::insert_blank_keyframe(scene, layer, at),
        FrameOperation::ClearKeyframe => match to {
            Some(to) => frames::clear_keyframes(scene, layer, at, to),
            None => frames::clear_keyframe(scene, layer, at),
        },
        _ => None,
    }
    .with_context(|| format!("{op:?} does not apply at frame {at} of this layer"))?;
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(json!({ "applied": format!("{op:?}"), "frame": at }))
}

/// Mark Keyframe: the keyframes with a frame in `from..=to` take the mark, as one undo step.
fn mark_keyframe(
    session: &mut flare_history::EditorSession,
    path: &Path,
    (scene, layer_id): (flare_core::SceneId, flare_core::LayerId),
    (from, to): (u32, u32),
    mark: Option<&str>,
) -> Result<Value> {
    let text = mark.context("mark-keyframe needs --mark: a color name, an RRGGBB hex, or none")?;
    let color = flare_document::parse_keyframe_mark(text).with_context(|| {
        format!("{text:?} is not a keyframe mark: give red, orange, yellow, green, cyan, blue, purple, pink, an RRGGBB hex, or none")
    })?;
    let layer = session
        .document()
        .scenes()
        .first()
        .and_then(|s| s.timeline().layers().iter().find(|l| l.id() == layer_id))
        .context("layer disappeared")?;
    let commands = flare_editor::frames::mark_keyframes(scene, layer, from, to, color)
        .with_context(|| {
            format!("no keyframe in frames {from} to {to} of this layer would change: there is none, or each is marked that way already")
        })?;
    let marked = commands.len();
    session.apply(commands)?;
    commit(session, path)?;
    Ok(json!({
        "applied": "MarkKeyframe",
        "frame": from,
        "keyframes": marked,
        "mark": color.map(flare_document::keyframe_mark_name),
    }))
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum LayerOperation {
    Rename,
    Delete,
    Hide,
    Show,
    Lock,
    Unlock,
    Up,
    Down,
    /// Move the layer (a folder with everything in it) to just above `--before`, or to the
    /// bottom without it, into the folder `--folder` or out of any folder without it.
    Move,
    /// Show every hidden layer (`--layer` is not needed).
    ShowAll,
    /// Lock every layer but this one and the folders it is in, and unlock those.
    LockOthers,
    /// Hide every layer but this one and the folders it is in, and show those.
    HideOthers,
    /// Put a copy of the layer (a folder with everything in it) just above it.
    Duplicate,
    /// Draw the layer see-through on the stage while editing (`--percent`, 0 to 100); exports
    /// always draw it whole.
    Opacity,
    /// The layer keeps its last drawing on show past its last keyframe, until something new is
    /// drawn or a blank keyframe ends it.
    Hold,
    /// The layer shows nothing after its last keyframe, as Animate's layers do.
    Release,
    /// Mix the layer with the layers under it by `--mode` (Normal lays it on top).
    Blend,
    /// Convert the layer to a raster layer, painted in pixels: its shapes and instances are drawn
    /// into a painting on each keyframe.
    Raster,
    /// Convert the layer to a vector layer: its paintings are traced into filled shapes.
    Vector,
    /// Silence the layer's sounds and those of the symbols on it (and of every layer in it, for
    /// a folder), in playback, videos and what is published.
    Mute,
    /// Let a muted layer's sounds play again.
    Unmute,
    /// Make the layer solo: while any layer is, the stage shows only the solo ones. Exports
    /// draw every layer.
    Solo,
    /// Make a solo layer an ordinary one again.
    Unsolo,
    /// Set the layer's depth behind the stage by `--depth`, or key it on `--frame`: the depth
    /// tweens between keys. Works through the camera (see Layer Depth in UI.md).
    Depth,
    /// Remove the depth key on `--frame`.
    RemoveDepthKey,
    /// Take every depth key away, keeping the depth the layer has at `--frame` (0 by default).
    ClearDepthKeys,
    /// Attach the layer to the camera: through it the layer stays where it is drawn on screen.
    Attach,
    /// Detach the layer from the camera again.
    Detach,
}

/// Where `move` puts a layer: above which layer, and in which folder. The depth values travel
/// with it for the depth operations (see `depth.rs`), by `with_depth`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LayerPlace {
    pub before: Option<Uuid>,
    pub folder: Option<Uuid>,
    pub depth: LayerDepthArgs,
}

/// Sets how opaque the stage draws a layer while editing, as one undo step.
pub fn layer_opacity(path: &Path, layer: Option<Uuid>, percent: Option<u8>) -> Result<Value> {
    let percent = percent.context("opacity needs --percent, 0 to 100")?;
    if percent > 100 {
        anyhow::bail!("--percent is 0 to 100, not {percent}");
    }
    let mut session = open(path)?;
    let (scene, layer) = target_layer(&session, layer)?;
    session.apply([flare_commands::Command::UpdateLayer {
        scene,
        layer,
        change: flare_commands::LayerChange::ViewOpacity(percent),
    }])?;
    commit(&session, path)?;
    Ok(json!({ "applied": "Opacity", "layer": layer.as_uuid(), "percent": percent }))
}

/// Sets how a layer is mixed with the layers under it, as one undo step (none when it already is).
pub fn layer_blend(path: &Path, layer: Option<Uuid>, mode: Option<&str>) -> Result<Value> {
    let mode = mode.context("blend needs --mode, such as multiply or screen")?;
    let blend = flare_document::LayerBlend::parse(mode).with_context(|| {
        let known: Vec<&str> = flare_document::LayerBlend::ALL
            .iter()
            .map(|b| b.name())
            .collect();
        format!("unknown blend mode {mode:?}; one of {}", known.join(", "))
    })?;
    let mut session = open(path)?;
    let (scene, layer) = target_layer(&session, layer)?;
    let commands = flare_commands::layers::set_blend(session.document(), scene, layer, blend)?;
    let changed = !commands.is_empty();
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(
        json!({ "applied": "Blend", "layer": layer.as_uuid(), "mode": blend.name(), "changed": changed }),
    )
}

/// Converts a layer to a raster or a vector layer, keeping what it shows (its shapes drawn into
/// paintings, or its paintings traced into shapes), as one undo step (none when it already is).
pub fn layer_kind(path: &Path, layer: Option<Uuid>, raster: bool) -> Result<Value> {
    let mut session = open(path)?;
    let (scene, layer) = target_layer(&session, layer)?;
    let commands =
        flare_runtime::convert_layer(session.document(), scene, layer, raster, "Painting")?;
    let changed = !commands.is_empty();
    session.apply(commands)?;
    commit(&session, path)?;
    let kind = if raster { "raster" } else { "vector" };
    Ok(json!({ "applied": kind, "layer": layer.as_uuid(), "changed": changed }))
}

/// Layer management on the first scene. `layer` defaults to the first layer.
pub fn layer_op(
    path: &Path,
    op: LayerOperation,
    layer: Option<Uuid>,
    name: Option<&str>,
    place: LayerPlace,
) -> Result<Value> {
    use flare_editor::layer_ops;
    if op.is_depth() {
        return layer_depth(path, layer, op, place.depth);
    }
    let mut session = open(path)?;
    let (scene, layer) = target_layer(&session, layer)?;
    let named = |id: Option<Uuid>| -> Result<Option<flare_core::LayerId>> {
        id.map(|id| target_layer(&session, Some(id)).map(|(_, l)| l))
            .transpose()
    };
    let (before, folder) = (named(place.before)?, named(place.folder)?);
    let document = session.document();
    let mut copy = None;
    let commands = match op {
        LayerOperation::Rename => {
            layers::rename(scene, layer, name.context("rename needs --name")?)?
        }
        LayerOperation::Delete => layers::delete(document, scene, layer)?,
        LayerOperation::Hide => layers::set_visible(scene, layer, false),
        LayerOperation::Show => layers::set_visible(scene, layer, true),
        LayerOperation::Lock => layers::set_locked(scene, layer, true),
        LayerOperation::Unlock => layers::set_locked(scene, layer, false),
        LayerOperation::Up => layers::move_by(document, scene, layer, -1)?,
        LayerOperation::Down => layers::move_by(document, scene, layer, 1)?,
        LayerOperation::Move => {
            let commands = layers::move_to(document, scene, layer, before, folder)?;
            if commands.is_empty() {
                anyhow::bail!("the layer is already there");
            }
            commands
        }
        LayerOperation::ShowAll => layer_ops::show_all(document, scene),
        LayerOperation::LockOthers => layer_ops::lock_others(document, scene, layer)?,
        LayerOperation::HideOthers => layer_ops::hide_others(document, scene, layer)?,
        LayerOperation::Opacity => anyhow::bail!("opacity needs --percent"),
        LayerOperation::Blend => anyhow::bail!("blend needs --mode"),
        LayerOperation::Raster | LayerOperation::Vector => {
            anyhow::bail!("{op:?} is handled with the layer's conversion")
        }
        LayerOperation::Hold => layers::set_hold(document, scene, layer, true)?,
        LayerOperation::Release => layers::set_hold(document, scene, layer, false)?,
        LayerOperation::Mute => layers::set_muted(document, scene, layer, true)?,
        LayerOperation::Unmute => layers::set_muted(document, scene, layer, false)?,
        LayerOperation::Solo => layers::set_solo(document, scene, layer, true)?,
        LayerOperation::Unsolo => layers::set_solo(document, scene, layer, false)?,
        LayerOperation::Depth
        | LayerOperation::RemoveDepthKey
        | LayerOperation::ClearDepthKeys
        | LayerOperation::Attach
        | LayerOperation::Detach => {
            anyhow::bail!("{op:?} is handled with the layer's depth")
        }
        LayerOperation::Duplicate => {
            let (commands, id) = layer_ops::duplicate(document, scene, layer)?;
            copy = Some(id);
            commands
        }
    };
    session.apply(commands)?;
    commit(&session, path)?;
    Ok(
        json!({ "applied": format!("{op:?}"), "layer": layer.as_uuid(), "copy": copy.as_ref().map(|c| c.as_uuid()) }),
    )
}
