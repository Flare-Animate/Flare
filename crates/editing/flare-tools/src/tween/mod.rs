//! Tweens and their easing: what a span does between its keyframe and the next.

use flare_commands::Command;
use flare_core::SceneId;
use flare_document::{Content, Document, Tween};

use crate::common::*;

mod bitmap;
mod inbetween;
mod motion;
pub mod spec;
pub use bitmap::{BitmapFrames, BitmapInbetweenError, MAX_BITMAP_INBETWEENS, bitmap_inbetweens};
pub use inbetween::{
    InbetweenError, MAX_INBETWEENS, create_inbetweens, set_interpolation, set_property_ease,
    set_property_eases,
};
pub use motion::{
    MAX_TWEEN_FRAMES, MotionTween, MotionTweenError, create_motion_tween, one_second,
};

/// Sets or clears the tween on a span: a motion tween on an instance or a camera keyframe, a shape
/// tween on a shape. In a keyframe of several elements it is the first element's.
/// `None` when the span is missing, the tween does not fit what the span holds, or it already
/// has that setting. The easing is kept.
pub fn set_tween(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    tween: Tween,
) -> Option<Vec<Command>> {
    let span = find_span(document, scene, at)?;
    // A tween is the first element's: a keyframe of several tweens it and holds the others.
    let fits = matches!(
        (span.content(), tween),
        (_, Tween::None)
            | (Content::Instance(_) | Content::Camera(_), Tween::Linear)
            | (Content::Shape(_), Tween::Shape)
    );
    if !fits || span.tween() == tween {
        return None;
    }
    let replacement = span.clone().with_tween(tween).with_ease(span.ease());
    Some(vec![
        Command::RemoveSpan {
            scene,
            layer: at.layer,
            start: at.start,
        },
        Command::InsertSpan {
            scene,
            layer: at.layer,
            span: replacement,
        },
    ])
}

/// Sets the easing of the span's tween, from `-MAX_EASE` to `MAX_EASE` (clamped). `None` when the
/// span is missing or has that easing already.
pub fn set_ease(
    document: &Document,
    scene: SceneId,
    at: SpanRef,
    ease: i8,
) -> Option<Vec<Command>> {
    let span = find_span(document, scene, at)?;
    let replacement = span.clone().with_ease(ease);
    if replacement.ease() == span.ease() {
        return None;
    }
    Some(vec![
        Command::RemoveSpan {
            scene,
            layer: at.layer,
            start: at.start,
        },
        Command::InsertSpan {
            scene,
            layer: at.layer,
            span: replacement,
        },
    ])
}

#[cfg(test)]
#[cfg(test)]
mod bitmap_tests;
#[cfg(test)]
mod motion_tests;
#[cfg(test)]
mod tests;
