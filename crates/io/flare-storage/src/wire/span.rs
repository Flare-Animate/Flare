//! A keyframe as stored, with what it keeps when frozen for export.

use std::num::NonZeroU32;

use flare_core::{DocumentPoint, Rgba8};
use flare_document::{FrameSpan, Frozen, ShapeHint, Tween};
use serde::{Deserialize, Serialize};

use super::content::{build_content, wire_content};
use super::timeline::{ContentWire, TweenWire};
use crate::StorageError;

#[derive(Serialize, Deserialize)]
pub(super) struct SpanWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) interp: Option<super::interp::InterpWire>,
    /// An ease per part of a classic tween; absent when one serves all, and in older files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) eases: Option<super::interp::EasesWire>,
    #[serde(default)]
    pub(super) tween: TweenWire,
    /// Easing of the tween; spans saved before it have none.
    #[serde(default)]
    pub(super) ease: i8,
    pub(super) start: u32,
    pub(super) duration: u32,
    pub(super) content: ContentWire,
    /// More elements above `content`; absent in files written before a span could hold several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) extras: Vec<ContentWire>,
    /// The keyframe's timeline mark, RGB; absent when unmarked and in files from before marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mark: Option<[u8; 3]>,
    /// What bends the keyframe's elements; absent when nothing does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) deformer: Option<super::deform::DeformerWire>,
    /// What a keyframe frozen for export keeps; absent on an ordinary keyframe, and in files
    /// written before freezing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) frozen: Option<FrozenWire>,
    /// The shape hints of the shape tween this keyframe starts, `a` first; absent when there are
    /// none, and in files written before shape hints.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) hints: Vec<ShapeHintWire>,
}

/// One shape hint: its point on this keyframe and the point it becomes on the next.
#[derive(Serialize, Deserialize)]
pub(super) struct ShapeHintWire {
    start: [f64; 2],
    end: [f64; 2],
}

impl ShapeHintWire {
    fn of(hint: &ShapeHint) -> Self {
        Self {
            start: hint.start().as_vec().to_array(),
            end: hint.end().as_vec().to_array(),
        }
    }

    fn build(self) -> Result<ShapeHint, StorageError> {
        let point = |[x, y]: [f64; 2]| {
            DocumentPoint::new(x, y)
                .map_err(|_| StorageError::Corrupt("non-finite shape hint".into()))
        };
        Ok(ShapeHint::new(point(self.start)?, point(self.end)?))
    }
}

/// A frozen keyframe: the keyframes its run replaced (on the run's first keyframe only) and
/// whether the layer's effects are drawn into it.
#[derive(Serialize, Deserialize)]
pub(super) struct FrozenWire {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) original: Vec<SpanWire>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) effects: bool,
}

impl SpanWire {
    pub(super) fn of(span: &FrameSpan) -> Self {
        Self {
            tween: match span.tween() {
                Tween::None => TweenWire::None,
                Tween::Linear => TweenWire::Linear,
                Tween::Shape => TweenWire::Shape,
            },
            ease: span.ease(),
            interp: span
                .interp()
                .as_ref()
                .map(super::interp::InterpWire::from_interp),
            eases: span
                .property_eases()
                .map(|e| super::interp::EasesWire::of(&e)),
            start: span.start(),
            duration: span.duration().get(),
            content: wire_content(span.content()),
            extras: span.extras().iter().map(wire_content).collect(),
            mark: span.mark().map(|c| [c.r, c.g, c.b]),
            deformer: super::deform::DeformerWire::of(span.deformer()),
            frozen: span.frozen().map(|f| FrozenWire {
                original: f.original().iter().map(Self::of).collect(),
                effects: f.effects_drawn(),
            }),
            hints: span.hints().iter().map(ShapeHintWire::of).collect(),
        }
    }

    pub(super) fn build(self) -> Result<FrameSpan, StorageError> {
        let duration = NonZeroU32::new(self.duration)
            .ok_or_else(|| StorageError::Corrupt("zero-length span".into()))?;
        let content = build_content(self.content)?;
        let extras = self
            .extras
            .into_iter()
            .map(build_content)
            .collect::<Result<Vec<_>, _>>()?;
        let tween = match self.tween {
            TweenWire::None => Tween::None,
            TweenWire::Linear => Tween::Linear,
            TweenWire::Shape => Tween::Shape,
        };
        let frozen = match self.frozen {
            None => None,
            Some(frozen) if frozen.original.is_empty() => Some(Frozen::later(frozen.effects)),
            Some(frozen) => {
                // A frozen keyframe's originals hold no frozen keyframes, so this goes one deep.
                let original = frozen
                    .original
                    .into_iter()
                    .map(Self::build)
                    .collect::<Result<Vec<_>, _>>()?;
                Some(
                    Frozen::first(original, frozen.effects)
                        .map_err(|e| StorageError::Corrupt(e.to_string()))?,
                )
            }
        };
        let hints = self
            .hints
            .into_iter()
            .map(ShapeHintWire::build)
            .collect::<Result<Vec<_>, _>>()?;
        FrameSpan::new(self.start, duration, content)
            .with_extras(extras)?
            .with_tween(tween)
            .with_ease(self.ease)
            .with_interp(
                self.interp
                    .as_ref()
                    .map(super::interp::InterpWire::build)
                    .transpose()?,
            )
            .with_property_eases(
                self.eases
                    .as_ref()
                    .map(super::interp::EasesWire::build)
                    .transpose()?,
            )
            .with_mark(self.mark.map(|[r, g, b]| Rgba8::opaque(r, g, b)))
            .with_deformer(self.deformer.map(|d| d.build()).transpose()?)
            .with_frozen(frozen)
            .with_hints(hints)
            .map_err(|e| StorageError::Corrupt(e.to_string()))
    }
}
