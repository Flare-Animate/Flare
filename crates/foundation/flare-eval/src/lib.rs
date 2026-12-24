//! Pure frame evaluation: document + scene + frame -> placed instances.
//!
//! No I/O, rendering or UI state. Instances are identified by their instance *path*, so
//! two occurrences of one symbol keep separate clocks and transforms. Graphic symbols
//! are parent-clocked: child frame = frames since the instance span began, looping over
//! the symbol's length, as a Movie Clip does when it is baked into a movie. A Button shows its
//! first frame, the Up state, whatever the frame: it has no pointer to bring on the others. Tweens are
//! evaluated here too: motion tweens move an instance, shape tweens build the in-between shapes
//! (so a shape can be owned, not borrowed from the document), and both can be eased.
#![forbid(unsafe_code)]

use std::borrow::Cow;

use flare_core::{InstanceId, LayerId, Rgba8, SceneId};
use flare_document::{ColorTransform, Content, Document, Instance, Layer, Shape, Timeline};
use glamx::DAffine2;

pub(crate) const MAX_DEPTH: usize = 64;
pub(crate) const MAX_NODES: usize = 100_000;

mod effects;
mod frame;
mod layer_flags;
mod only;

use layer_flags::{hidden_by_folder, view_alpha_of, within};
use only::Top;

pub use only::{evaluate_frame_of_layer, evaluate_frame_of_layer_without_camera};

pub use effects::MAX_EFFECT_RUNS;
pub use frame::{ClipShape, DrawnBitmap, DrawnShape, EffectRun, EvalError, Frame, Placed};

fn scene_of(document: &Document, scene: SceneId) -> Result<&flare_document::Scene, EvalError> {
    document
        .scenes()
        .iter()
        .find(|candidate| candidate.id() == scene)
        .ok_or(EvalError::NoSuchScene(scene))
}

/// Placed instances at `frame`, parents before children, bottom layer drawn first.
pub fn evaluate(document: &Document, scene: SceneId, frame: u32) -> Result<Vec<Placed>, EvalError> {
    Ok(evaluate_frame(document, scene, frame)?.placed)
}

/// Placed instances and drawn shapes at `frame`, as the camera sees them: the picture every
/// export and the stage's preview show. A scene without a camera is seen as drawn.
pub fn evaluate_frame(
    document: &Document,
    scene: SceneId,
    frame: u32,
) -> Result<Frame<'_>, EvalError> {
    let view = camera_view(document, scene_of(document, scene)?.timeline(), frame);
    evaluate_frame_seen_by(document, scene, frame, view, false, None)
}

/// [`evaluate_frame`] with the camera ignored: the scene in its own coordinates, which is what
/// is edited, so what is picked and drawn on the stage lines up with what was drawn.
pub fn evaluate_frame_without_camera(
    document: &Document,
    scene: SceneId,
    frame: u32,
) -> Result<Frame<'_>, EvalError> {
    evaluate_frame_seen_by(document, scene, frame, DAffine2::IDENTITY, true, None)
}

fn evaluate_frame_seen_by(
    document: &Document,
    scene: SceneId,
    frame: u32,
    view: DAffine2,
    show_reference: bool,
    only: Option<LayerId>,
) -> Result<Frame<'_>, EvalError> {
    let scene = scene_of(document, scene)?;
    let mut out = Frame::default();
    walk(
        document,
        scene.timeline(),
        frame,
        view,
        &mut Vec::new(),
        &[],
        ColorTransform::IDENTITY,
        Top {
            show_reference,
            only,
        },
        &mut out,
    )?;
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn walk<'a>(
    document: &'a Document,
    timeline: &'a Timeline,
    frame: u32,
    parent: DAffine2,
    path: &mut Vec<InstanceId>,
    inherited: &[usize],
    color: ColorTransform,
    top: Top,
    out: &mut Frame<'a>,
) -> Result<(), EvalError> {
    let Top {
        show_reference,
        only,
    } = top;
    if path.len() >= MAX_DEPTH {
        return Err(EvalError::TooDeep);
    }
    let layers = timeline.layers();
    // Layers are ordered top to bottom, so draw in reverse.
    for (index, layer) in layers.iter().enumerate().rev() {
        // A mask layer is never drawn itself; a hidden one stops masking.
        if !layer.is_visible()
            || layer.is_mask()
            || layer.is_guide()
            || layer.is_camera()
            || layer.is_folder()
            // A reference layer (a mannequin to draw over) shows on the stage only, never in
            // an export, in a symbol or in what is published.
            || (layer.is_reference() && !(show_reference && path.is_empty()))
            || hidden_by_folder(layers, index)
            // Solo is a way of looking at the scene being edited: exports draw every layer.
            || (show_reference && path.is_empty() && layer_flags::hidden_by_solo(layers, index))
            || only.is_some_and(|layer| !within(layers, index, layer))
        {
            continue;
        }
        let mut clips = inherited.to_vec();
        if let Some(mask) = index
            .checked_sub(1)
            .map(|above| &layers[above])
            .filter(|above| above.is_mask() && above.is_visible())
        {
            let mut scratch = Frame::default();
            walk_layer(
                document,
                mask,
                frame,
                parent * link::of(layers, index - 1, frame),
                path,
                Steer::default(),
                &mut scratch,
            )?;
            if out.placed.len() + out.shapes.len() + scratch.shapes.len() >= MAX_NODES {
                return Err(EvalError::TooManyNodes);
            }
            clips.push(out.clips.len());
            out.clips.push(
                scratch
                    .shapes
                    .into_iter()
                    .map(|drawn| ClipShape {
                        shape: drawn.shape,
                        phase: drawn.phase,
                        transform: drawn.transform,
                    })
                    .collect(),
            );
        }
        // A visible motion guide directly above steers this layer's motion tweens.
        let guide = link::guide_over(layers, index, frame);
        let (shapes, bitmaps) = (out.shapes.len(), out.bitmaps.len());
        walk_layer(
            document,
            layer,
            frame,
            parent * link::of(layers, index, frame),
            path,
            Steer {
                clips: &clips,
                guide,
                outline: Some(layer.outline_or_default(index)),
                color,
            },
            out,
        )?;
        // A layer that follows another is bent by that one's deformers, as its artwork is.
        if layer.link().is_some() {
            deform::bend_by_followed(out, (shapes, bitmaps), layers, index, frame, parent);
        }
        // What a scene layer drew, symbols inside it too, knows the layer, to draw it as
        // outlines when that layer is shown so.
        if path.is_empty() {
            let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
            out.shapes[shapes..]
                .iter_mut()
                .filter(|s| s.layer == 0)
                .for_each(|s| s.layer = number);
        }
        // A transparent layer (or folder) fades all it drew, symbols inside it too.
        let alpha = view_alpha_of(layers, index);
        if alpha < 1.0 {
            let sheet = u32::try_from(index + 1).unwrap_or(u32::MAX);
            let sheet = |own: u32| if path.is_empty() { sheet } else { own };
            out.shapes[shapes..].iter_mut().for_each(|s| {
                (s.view_alpha, s.sheet) = (s.view_alpha * alpha, sheet(s.sheet));
            });
            out.bitmaps[bitmaps..].iter_mut().for_each(|b| {
                (b.view_alpha, b.sheet) = (b.view_alpha * alpha, sheet(b.sheet));
            });
        }
        if path.is_empty() {
            effects::record(document, layer, frame, (shapes, bitmaps), out);
        }
    }
    Ok(())
}

/// What shapes how one layer is walked: the mask regions its shapes lie inside, and the motion
/// guide whose path its tweens follow.
#[derive(Clone, Copy, Default)]
struct Steer<'s> {
    clips: &'s [usize],
    guide: Option<&'s Shape>,
    /// The layer's outline color; the first palette color when not known.
    outline: Option<Rgba8>,
    /// The color effects of the instances the layer is inside, outermost last.
    color: ColorTransform,
}

/// One layer's content at `frame`, added to `out` with the given clip regions.
fn walk_layer<'a>(
    document: &'a Document,
    layer: &'a Layer,
    frame: u32,
    parent: DAffine2,
    path: &mut Vec<InstanceId>,
    steer: Steer<'_>,
    out: &mut Frame<'a>,
) -> Result<(), EvalError> {
    let Some(span) = layer.span_at(frame) else {
        return Ok(());
    };
    let started = (out.shapes.len(), out.bitmaps.len());
    walk_elements(document, layer, span, frame, parent, path, steer, out)?;
    // A keyframe's deformer bends all it drew, in the layer's space.
    if let Some(deformer) = deform::of_span(layer, span, frame) {
        deform::bend(out, started, parent, &deformer);
    }
    Ok(())
}

/// The elements of `layer`'s keyframe `span` at `frame`, added to `out`.
#[allow(clippy::too_many_arguments)]
fn walk_elements<'a>(
    document: &'a Document,
    layer: &'a Layer,
    span: &'a flare_document::FrameSpan,
    frame: u32,
    parent: DAffine2,
    path: &mut Vec<InstanceId>,
    steer: Steer<'_>,
    out: &mut Frame<'a>,
) -> Result<(), EvalError> {
    let Steer {
        clips,
        guide,
        outline,
        color,
    } = steer;
    // Every element of the span is drawn, the first at the bottom. A tween is the first element's:
    // the in-between shape and transform apply to it alone, and the others stay as they are.
    for (index, element) in span.elements().enumerate() {
        if out.placed.len() + out.shapes.len() + out.bitmaps.len() >= MAX_NODES {
            return Err(EvalError::TooManyNodes);
        }
        match element {
            Content::Empty => {}
            Content::Shape(shape) => {
                let (mut shape, mut phase) = if index == 0 {
                    shape_at(layer, span, frame, shape)
                } else {
                    (Cow::Borrowed(shape), 0)
                };
                if !color.is_identity() {
                    phase = color::phase_with(phase, &color);
                    shape = Cow::Owned(color::recolored(&shape, &color));
                }
                let fill_bitmap = shape
                    .bitmap_fill()
                    .and_then(|fill| document.bitmap(fill.bitmap()));
                out.shapes.push(DrawnShape {
                    path: path.clone(),
                    shape,
                    phase,
                    transform: parent,
                    clips: clips.to_vec(),
                    outline: outline.unwrap_or(flare_document::OUTLINE_PALETTE[0]),
                    fill_bitmap,
                    view_alpha: 1.0,
                    sheet: 0,
                    layer: 0,
                });
            }
            Content::Instance(instance) => {
                // Only the first element of a span takes the span's tween.
                let own = if index == 0 {
                    tweened_color(layer, frame, instance)
                } else {
                    instance.color_effect().transform()
                };
                let local = if index == 0 {
                    // One bad tween must not blank the frame: hold the keyframe and say so.
                    hold_on_error(
                        tweened(layer, frame, instance, guide),
                        instance.transform().as_affine(),
                        &mut out.warnings,
                    )
                } else {
                    instance.transform().as_affine()
                };
                let started = (out.shapes.len(), out.bitmaps.len());
                walk_instance(
                    document,
                    instance,
                    (parent * local, own.then(color)),
                    span.start(),
                    frame,
                    path,
                    clips,
                    out,
                )?;
                // An instance's deformer bends its symbol's artwork, in the symbol's space.
                if let Some(deformer) = deform::of_instance(layer, frame, instance, index) {
                    deform::bend(out, started, parent * local, &deformer);
                }
            }
            Content::Bitmap(placed) => {
                if let Some(bitmap) = document.bitmap(placed.bitmap()) {
                    out.bitmaps.push(DrawnBitmap {
                        path: path.clone(),
                        bitmap,
                        transform: parent * placed.transform().as_affine(),
                        opacity: placed.opacity(),
                        color,
                        after_shapes: out.shapes.len(),
                        clips: clips.to_vec(),
                        view_alpha: 1.0,
                        sheet: 0,
                        warp: placed.warp(),
                    });
                }
            }
            // The camera is not drawn: it moves everything else (see `camera_view`).
            Content::Camera(_) => {}
            Content::Armature(_) => {
                let Some(posed) = armature::armature_at(layer, span, frame) else {
                    continue;
                };
                let started = armature::run_start(layer, span);
                for (joint, placed) in posed.joints().iter().zip(posed.placements()) {
                    if out.placed.len() + out.shapes.len() >= MAX_NODES {
                        return Err(EvalError::TooManyNodes);
                    }
                    walk_instance(
                        document,
                        joint.instance(),
                        (
                            parent * placed,
                            joint.instance().color_effect().transform().then(color),
                        ),
                        started,
                        frame,
                        path,
                        clips,
                        out,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// One instance placed by `transform` (into scene space), its colors changed by `color` (its own
/// effect inside its parents'), and followed into its symbol, whose clock started at frame
/// `started`.
#[allow(clippy::too_many_arguments)]
fn walk_instance<'a>(
    document: &'a Document,
    instance: &Instance,
    (transform, color): (DAffine2, ColorTransform),
    started: u32,
    frame: u32,
    path: &mut Vec<InstanceId>,
    clips: &[usize],
    out: &mut Frame<'a>,
) -> Result<(), EvalError> {
    path.push(instance.id());
    out.placed.push(Placed {
        path: path.clone(),
        symbol: instance.symbol(),
        transform,
        color,
    });
    if let Some(symbol) = document.symbol(instance.symbol()) {
        let length = symbol.timeline().frame_count();
        if length > 0 {
            let elapsed = u64::from(frame.saturating_sub(started));
            let local = child_frame(symbol.kind(), instance.playback(), elapsed, length);
            walk(
                document,
                symbol.timeline(),
                local,
                transform,
                path,
                clips,
                color,
                Top::default(),
                out,
            )?;
        }
    }
    path.pop();
    Ok(())
}

/// The frame of its symbol an instance shows `elapsed` frames after its span began. A Button
/// holds its first frame. A Graphic follows its playback: it starts at its first frame and then
/// loops, plays to the end and holds the last frame, or holds the first frame; the reverse modes
/// count down instead, wrapping or holding the symbol's first frame. A Movie Clip
/// loops from its first frame, as it would in a movie.
fn child_frame(
    kind: flare_document::SymbolKind,
    playback: flare_document::Playback,
    elapsed: u64,
    length: u64,
) -> u32 {
    use flare_document::{PlayMode, SymbolKind};
    // A symbol with no frames has nothing to show; frame 0 keeps the modulo below defined.
    if length == 0 {
        return 0;
    }
    let last = length - 1;
    let frame = match kind {
        SymbolKind::Button => 0,
        SymbolKind::MovieClip => elapsed % length,
        SymbolKind::Graphic => {
            let first = u64::from(playback.first_frame).min(last);
            match playback.mode {
                PlayMode::SingleFrame => first,
                PlayMode::PlayOnce => (first + elapsed).min(last),
                PlayMode::Loop => (first + elapsed) % length,
                PlayMode::PlayOnceReverse => first.saturating_sub(elapsed),
                // `first < length`, so adding `length` keeps the subtraction from going below 0.
                PlayMode::LoopReverse => (first + length - elapsed % length) % length,
            }
        }
    };
    u32::try_from(frame).unwrap_or(u32::MAX)
}

mod affine;
mod armature;
mod color;
mod deform;
mod tween;

use tween::{hold_on_error, shape_at, tweened, tweened_color};

pub use deform::{tweened_deformer, tweened_span_deformer};
pub use tween::{can_tween, tweened_instance};
mod camera;
mod guide;
mod inbetween;
mod level;
mod link;
mod morph;
mod morph_hints;
mod sounds;

pub use armature::armature_at;
pub use camera::{camera_at, camera_view};
pub use level::{Level, LevelContent, LevelItem, evaluate_level, symbol_frame};
pub use link::{followed_instance, link_matrix};
pub use morph::{eased, morph, morph_hinted, span_fraction};
pub use morph_hints::{HINT_TOLERANCE, nearest_outline_point};
pub use sounds::{SoundStart, sound_starts};

pub use guide::{flatten, point_along};
pub use inbetween::inbetween_content;

#[cfg(test)]
mod tests;
