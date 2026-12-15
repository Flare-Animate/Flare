//! Moving or transforming what a frame shows when that frame is not a keyframe of its own.
//!
//! A layer that holds its drawing shows its last keyframe on every frame after it. Changing the
//! drawing there must not reach back into the frames before, so the change starts a keyframe at
//! the frame (a copy of everything held, then the change applied to the copy) and the keyframe
//! it was held from is kept as long as it was, up to the frame.
//!
//! A motion tween is the same, as Animate's is: moving, turning or scaling the tweened instance
//! part of the way along starts a keyframe there, holding the pose the tween showed (then
//! changed), and the tween runs on from the earlier keyframe to it and from it to the next. So a
//! ball is dropped by going to the frame it lands on and dragging it down. A layer under a
//! motion guide is not split: its tween follows the guide from end to end. Anywhere else the
//! edit is the plain one on the span that shows.

use std::num::NonZeroU32;

use flare_commands::{Command, apply_all};
use flare_core::{InstanceId, LayerId, SceneId, Transform2D};
use flare_document::{Content, Document, FrameSpan, Instance, Layer, Tween};
use glamx::{DAffine2, DVec2};

use super::transform_many;
use crate::common::{SpanRef, find_span, fresh_content, scene_timeline};

/// The keyframes that start at `frame` for every ref whose span is only held there, or is a
/// motion tween part of the way along, with the refs as they are once those keyframes exist.
/// Other refs are returned unchanged. `None` when there is nothing to start (no ref needs it).
pub fn own_held(
    document: &Document,
    scene: SceneId,
    refs: &[SpanRef],
    frame: u32,
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    let timeline = scene_timeline(document, scene)?;
    let layers = timeline.layers();
    let to_end = u32::try_from(timeline.frame_count())
        .unwrap_or(u32::MAX)
        .saturating_sub(frame);
    let mut commands = Vec::new();
    let mut mapped = Vec::with_capacity(refs.len());
    let mut started: Vec<(LayerId, u32)> = Vec::new();
    for at in refs {
        let Some(index) = layers.iter().position(|layer| layer.id() == at.layer) else {
            mapped.push(*at);
            continue;
        };
        let layer = &layers[index];
        let guided = index
            .checked_sub(1)
            .is_some_and(|above| layers[above].is_guide());
        let split = match held_at(layer, at, frame) {
            Some(held) => Some((held, held_copy(held, frame, to_end)?)),
            None if !guided => match tweened_at(layer, at, frame) {
                Some(span) => Some((span, tween_copy(layer, span, frame)?)),
                None => None,
            },
            None => None,
        };
        let Some((old, copy)) = split else {
            mapped.push(*at);
            continue;
        };
        mapped.push(SpanRef {
            start: frame,
            ..*at
        });
        if started.contains(&(at.layer, at.start)) {
            continue;
        }
        started.push((at.layer, at.start));
        let before = NonZeroU32::new(frame.checked_sub(old.start())?)?;
        commands.push(Command::RemoveSpan {
            scene,
            layer: at.layer,
            start: old.start(),
        });
        // The earlier part keeps its tween, which now runs to the new keyframe.
        commands.push(Command::InsertSpan {
            scene,
            layer: at.layer,
            span: old.retimed(old.start(), before),
        });
        commands.push(Command::InsertSpan {
            scene,
            layer: at.layer,
            span: copy,
        });
    }
    (!commands.is_empty()).then_some((commands, mapped))
}

/// The still keyframe `at` names when `layer` only holds it on to `frame`, past its end.
fn held_at<'l>(layer: &'l Layer, at: &SpanRef, frame: u32) -> Option<&'l FrameSpan> {
    if layer.span_covering(frame).is_some() {
        return None;
    }
    layer
        .span_at(frame)
        .filter(|span| span.start() == at.start && span.tween() == Tween::None)
}

/// The motion-tweened keyframe `at` names when `frame` is part of the way along it.
fn tweened_at<'l>(layer: &'l Layer, at: &SpanRef, frame: u32) -> Option<&'l FrameSpan> {
    layer.span_covering(frame).filter(|span| {
        span.start() == at.start
            && span.start() < frame
            && span.tween() == Tween::Linear
            && matches!(span.content(), Content::Instance(_))
    })
}

/// Everything `held` holds, copied into a keyframe from `frame` for `to_end` frames.
fn held_copy(held: &FrameSpan, frame: u32, to_end: u32) -> Option<FrameSpan> {
    let elements: Vec<Content> = held
        .elements()
        .filter(|element| !matches!(element, Content::Empty))
        .map(|element| fresh_content(element, DAffine2::IDENTITY))
        .collect::<Option<_>>()?;
    let length = NonZeroU32::new(to_end).unwrap_or(NonZeroU32::MIN);
    FrameSpan::new(frame, length, Content::Empty)
        .with_motion_of(held)
        .with_elements(elements)
        .ok()
        .flatten()
}

/// The rest of the tween `span` from `frame` on, as a keyframe of its own: the tweened instance
/// as the tween shows it at `frame`, the others it holds copied, and the same tween and easing
/// on to the next keyframe. It is a new keyframe, so it starts unmarked.
fn tween_copy(layer: &Layer, span: &FrameSpan, frame: u32) -> Option<FrameSpan> {
    let Content::Instance(first) = span.content() else {
        return None;
    };
    let (matrix, color) = flare_eval::tweened_instance(layer, frame, first)?;
    let posed = Instance::new(
        InstanceId::new(),
        first.symbol(),
        Transform2D::new(matrix).ok()?,
    )
    .with_playback(first.playback())
    .with_silent(first.silent())
    .with_pivot(first.pivot())
    .with_color_effect(color)
    .ok()?
    // The pose the tween shows there, so the new keyframe looks as that frame did.
    .with_deformer(flare_eval::tweened_deformer(layer, frame, first));
    let mut elements = vec![Content::Instance(posed)];
    for element in span.elements().skip(1) {
        if !matches!(element, Content::Empty) {
            elements.push(fresh_content(element, DAffine2::IDENTITY)?);
        }
    }
    let length = NonZeroU32::new(u32::try_from(span.end().checked_sub(u64::from(frame))?).ok()?)?;
    FrameSpan::new(frame, length, Content::Empty)
        .with_motion_of(span)
        .with_mark(None)
        .with_deformer(flare_eval::tweened_span_deformer(layer, span, frame))
        .with_elements(elements)
        .ok()
        .flatten()
}

/// What `edit` makes of `refs` seen from `frame`: with held spans made keyframes of their own
/// first. The refs come back as they are after the commands, so a selection can follow.
fn at_frame(
    document: &Document,
    scene: SceneId,
    refs: &[SpanRef],
    frame: u32,
    edit: impl FnOnce(&Document, &[SpanRef]) -> Option<Vec<Command>>,
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    let Some((mut commands, mapped)) = own_held(document, scene, refs, frame) else {
        return edit(document, refs).map(|c| (c, refs.to_vec()));
    };
    let working = apply_all(document, commands.iter().cloned())
        .ok()
        .flatten()?;
    // The copy is checked to exist before it is edited: a ref must name something.
    mapped
        .iter()
        .all(|at| find_span(&working, scene, *at).is_some())
        .then_some(())?;
    commands.extend(edit(&working, &mapped)?);
    Some((commands, mapped))
}

/// [`translate_many`] for the frame `frame`: a held drawing is copied to a keyframe there first.
pub fn translate_many_at(
    document: &Document,
    scene: SceneId,
    refs: &[SpanRef],
    frame: u32,
    delta: DVec2,
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    if delta == DVec2::ZERO {
        return None;
    }
    transform_many_at(
        document,
        scene,
        refs,
        frame,
        DAffine2::from_translation(delta),
    )
}

/// [`transform_many`] for the frame `frame`: a held drawing is copied to a keyframe there first.
/// `matrix` is in the stage's space: on a layer that follows another it is carried into the
/// layer's own space, so what is dragged goes where the pointer took it.
pub fn transform_many_at(
    document: &Document,
    scene: SceneId,
    refs: &[SpanRef],
    frame: u32,
    matrix: DAffine2,
) -> Option<(Vec<Command>, Vec<SpanRef>)> {
    at_frame(document, scene, refs, frame, |doc, refs| {
        let timeline = scene_timeline(doc, scene)?;
        let mut layers: Vec<LayerId> = Vec::new();
        for at in refs {
            if !layers.contains(&at.layer) {
                layers.push(at.layer);
            }
        }
        let mut commands = Vec::new();
        for layer in layers {
            let link = flare_eval::link_matrix(timeline, layer, frame);
            let own: Vec<SpanRef> = refs
                .iter()
                .filter(|at| at.layer == layer)
                .copied()
                .collect();
            let local = link.inverse() * matrix * link;
            commands.extend(transform_many(doc, scene, &own, local).unwrap_or_default());
        }
        (!commands.is_empty()).then_some(commands)
    })
}
