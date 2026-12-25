//! Create Motion Tween, as Animate's: a drawing is made a symbol first, and a keyframe one frame
//! long gets a second of frames to move over. What then moves it is the edit part of the way
//! along, which starts a keyframe there (`free_transform::own_held`).

use std::num::NonZeroU32;

use flare_commands::{Command, apply_all};
use flare_core::{FrameRate, SceneId, SymbolId};
use flare_document::{Content, Document, SymbolKind, Tween};
use thiserror::Error;

use crate::common::*;
use crate::library::{Registration, SymbolError, convert_to_symbol};

/// The most frames Create Motion Tween gives a one-frame keyframe: a second at the fastest rate
/// a document can have.
pub const MAX_TWEEN_FRAMES: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MotionTweenError {
    #[error("there is no keyframe there to tween")]
    NoKeyframe,
    #[error("a motion tween moves a symbol instance or a drawing, and this keyframe holds neither")]
    NothingToMove,
    #[error(
        "the keyframe holds several things and a motion tween moves one: put it on a layer of its own, or convert it to one symbol first"
    )]
    SeveralThings,
    #[error("the keyframe has a tween already: remove it before making a motion tween")]
    AlreadyTweened,
    #[error("the drawing could not be made a symbol: {0}")]
    Symbol(SymbolError),
}

/// What Create Motion Tween does to a keyframe, as one batch.
#[derive(Debug, Clone, PartialEq)]
pub struct MotionTween {
    pub commands: Vec<Command>,
    /// The symbol a drawing was made into, when it was one.
    pub symbol: Option<SymbolId>,
    /// How many frames the tweened keyframe lasts now.
    pub frames: u32,
}

/// Frames in one second at `rate`, within 2 and [`MAX_TWEEN_FRAMES`].
pub fn one_second(rate: FrameRate) -> u32 {
    let frames = rate.per_second().round();
    if frames.is_finite() {
        // Within the clamp the cast is exact.
        frames.clamp(2.0, f64::from(MAX_TWEEN_FRAMES)) as u32
    } else {
        2
    }
}

/// Create Motion Tween on the keyframe at `at`. A symbol instance (or a camera keyframe) is
/// tweened as it is; a keyframe holding one drawing, or several things, has them made one Movie
/// Clip called `name` first,
/// its registration point in the middle so it scales and turns about its centre, and the
/// instance put where the drawing was. A keyframe one frame long with nothing right after it is
/// lengthened to a second (the document's frame rate), or up to the next keyframe if that is
/// sooner, so there is something to tween over. One undo step.
///
/// # Errors
/// See [`MotionTweenError`].
pub fn create_motion_tween(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    name: &str,
) -> Result<MotionTween, MotionTweenError> {
    let span = find_span(document, scene, at).ok_or(MotionTweenError::NoKeyframe)?;
    // A keyframe carries one tween: a shape tween would be lost, and its drawing should not become
    // a symbol behind the tween that was asked for.
    if span.tween() != Tween::None {
        return Err(MotionTweenError::AlreadyTweened);
    }
    let mut commands = Vec::new();
    let mut symbol = None;
    match span.content() {
        // Several things in the keyframe (a drawing of many strokes, or a drawing and symbols)
        // become one symbol first, as Animate's Classic Tween makes them one.
        _ if span.element_count() > 1 => {
            let all: Vec<SpanRef> = (0..span.element_count())
                .map(|element| SpanRef { element, ..at })
                .collect();
            let (converted, id) = crate::grouping::convert_many_to_symbol(
                document,
                scene,
                &all,
                name,
                SymbolKind::MovieClip,
                Registration::Center,
            )
            .map_err(|error| match error {
                SymbolError::NotAShape => MotionTweenError::SeveralThings,
                other => MotionTweenError::Symbol(other),
            })?;
            commands = converted;
            symbol = Some(id);
        }
        Content::Instance(_) | Content::Camera(_) => {}
        Content::Shape(_) => {
            let first = SpanRef { element: 0, ..at };
            let (converted, id) = convert_to_symbol(
                document,
                scene,
                first,
                name,
                SymbolKind::MovieClip,
                Registration::Center,
            )
            .map_err(MotionTweenError::Symbol)?;
            commands = converted;
            symbol = Some(id);
        }
        _ => return Err(MotionTweenError::NothingToMove),
    }
    let converted;
    let working = if commands.is_empty() {
        document
    } else {
        converted = apply_all(document, commands.iter().cloned())
            .ok()
            .flatten()
            .ok_or(MotionTweenError::NoKeyframe)?;
        &converted
    };
    let span = find_span(working, scene, at).ok_or(MotionTweenError::NoKeyframe)?;
    let layer = scene_timeline(working, scene)
        .and_then(|timeline| timeline.layers().iter().find(|l| l.id() == at.layer))
        .ok_or(MotionTweenError::NoKeyframe)?;
    let mut frames = span.duration().get();
    if frames == 1 && layer.span_at_start(span.end()).is_none() {
        let room = layer
            .spans()
            .iter()
            .find(|next| next.start() > span.start())
            .map_or(u32::MAX, |next| next.start() - span.start());
        frames = one_second(working.frame_rate()).min(room);
    }
    let length = NonZeroU32::new(frames).ok_or(MotionTweenError::NoKeyframe)?;
    let tweened = span
        .retimed(span.start(), length)
        .with_tween(Tween::Linear)
        .with_ease(span.ease());
    commands.push(Command::RemoveSpan {
        scene,
        layer: at.layer,
        start: at.start,
    });
    commands.push(Command::InsertSpan {
        scene,
        layer: at.layer,
        span: tweened,
    });
    Ok(MotionTween {
        commands,
        symbol,
        frames,
    })
}
