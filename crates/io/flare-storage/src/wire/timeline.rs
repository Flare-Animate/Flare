//! Layers, spans and the shapes inside them.

use crate::StorageError;
use flare_core::{DocumentPoint, LayerId, Rgba8, SoundId};
use flare_document::{
    Cap, FrameSpan, Join, Layer, LayerBlend, PathSegment, SoundCue, TextSource, Timeline, Tween,
};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

use super::content::{build_content, wire_content};
use super::fills::{BitmapFillWire, GradientWire};
use super::*;

#[derive(Serialize, Deserialize, Default)]
pub(super) enum TweenWire {
    #[default]
    None,
    Linear,
    Shape,
}

#[derive(Serialize, Deserialize)]
pub(super) enum SegmentWire {
    Move([f64; 2]),
    Line([f64; 2]),
    Cubic([f64; 6]),
    Close,
}

impl SegmentWire {
    pub(super) fn of(segment: &PathSegment) -> Self {
        let xy = |p: &DocumentPoint| p.as_vec().to_array();
        match segment {
            PathSegment::MoveTo(p) => Self::Move(xy(p)),
            PathSegment::LineTo(p) => Self::Line(xy(p)),
            PathSegment::CubicTo(a, b, c) => {
                let (a, b, c) = (xy(a), xy(b), xy(c));
                Self::Cubic([a[0], a[1], b[0], b[1], c[0], c[1]])
            }
            PathSegment::Close => Self::Close,
        }
    }

    pub(super) fn build(&self) -> Result<PathSegment, StorageError> {
        let point = |x: f64, y: f64| {
            DocumentPoint::new(x, y)
                .map_err(|_| StorageError::Corrupt("non-finite shape coordinate".into()))
        };
        Ok(match *self {
            Self::Move([x, y]) => PathSegment::MoveTo(point(x, y)?),
            Self::Line([x, y]) => PathSegment::LineTo(point(x, y)?),
            Self::Cubic([a, b, c, d, e, f]) => {
                PathSegment::CubicTo(point(a, b)?, point(c, d)?, point(e, f)?)
            }
            Self::Close => PathSegment::Close,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct StrokeWire {
    pub(super) width: f64,
    pub(super) rgba: [u8; 4],
    /// "butt", "round" or "square"; absent in older files, which meant round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) cap: Option<String>,
    /// "round", "bevel" or "miter"; absent in older files, which meant round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) join: Option<String>,
    /// "dashed", "dotted", "stipple", or a geometric name such as "zigzag"; absent means solid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) style: Option<String>,
}

/// The words of a text object and the font they are set in.
#[derive(Serialize, Deserialize)]
pub(super) struct TextWire {
    text: String,
    family: String,
    size: f32,
    #[serde(default)]
    bold: bool,
    #[serde(default)]
    italic: bool,
    origin: [f64; 2],
}

impl TextWire {
    pub(super) fn of(source: &TextSource) -> Self {
        Self {
            text: source.text().to_owned(),
            family: source.family().to_owned(),
            size: source.size(),
            bold: source.bold(),
            italic: source.italic(),
            origin: source.origin().as_vec().to_array(),
        }
    }

    pub(super) fn build(self) -> Result<TextSource, StorageError> {
        let origin = DocumentPoint::new(self.origin[0], self.origin[1])
            .map_err(|_| StorageError::Corrupt("non-finite text position".into()))?;
        TextSource::new(
            self.text,
            self.family,
            self.size,
            self.bold,
            self.italic,
            origin,
        )
        .map_err(|error| StorageError::Corrupt(error.to_string()))
    }
}

#[derive(Serialize, Deserialize)]
pub(super) enum ContentWire {
    Empty,
    Shape {
        id: String,
        path: Vec<SegmentWire>,
        rgba: [u8; 4],
        /// Absent in files written before strokes existed.
        #[serde(default)]
        stroke: Option<StrokeWire>,
        /// Absent in files written before gradients existed.
        #[serde(default)]
        gradient: Option<Box<GradientWire>>,
        /// Absent in files written before text could be edited again, and on shapes that are not
        /// text.
        #[serde(default)]
        text: Option<TextWire>,
        /// Part of the layer's merged drawing; absent for a drawing object, and in files written
        /// before Merge Drawing existed, where every shape was one.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        merged: bool,
        /// Painted with a library picture instead of the gradient or solid fill; absent otherwise.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bitmap_fill: Option<Box<BitmapFillWire>>,
    },
    Instance {
        id: String,
        symbol: String,
        matrix: [f64; 6],
        /// How a graphic plays: `loop`, `play once` or `single frame`. Absent in files written
        /// before the option existed, which loop from the first frame.
        #[serde(default)]
        play: Option<String>,
        #[serde(default)]
        first_frame: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<super::color::ColorWire>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deformer: Option<super::deform::DeformerWire>,
        /// Absent in files written before an instance could keep its symbol's sounds unheard.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        silent: bool,
        /// The point it turns and scales about, in its symbol's space; absent for the middle.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pivot: Option<[f64; 2]>,
    },
    /// Absent in files written before bitmaps existed.
    Bitmap {
        id: String,
        bitmap: String,
        matrix: [f64; 6],
        opacity: f32,
    },
    /// Absent in files written before cameras existed. The angle is in radians.
    Camera {
        center: [f64; 2],
        zoom: f64,
        rotation: f64,
    },
    /// Absent in files written before bones existed. Each keyframe of an armature layer holds
    /// the whole rig with its own pose.
    Armature {
        joints: Vec<super::armature::JointWire>,
    },
}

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
}

pub(super) fn default_visible() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
pub(super) struct LayerWire {
    pub(super) id: String,
    pub(super) name: String,
    /// Absent in files written before layer flags existed: visible and unlocked.
    #[serde(default = "default_visible")]
    pub(super) visible: bool,
    #[serde(default)]
    pub(super) locked: bool,
    /// Absent in files written before masks existed.
    #[serde(default)]
    pub(super) mask: bool,
    /// Absent in files written before folders existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) folder: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) parent: Option<String>,
    /// The layer it follows; absent when none, and in files from before layer parenting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) link: Option<super::link::LinkWire>,
    /// Absent in files written before motion guides existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) guide: bool,
    /// Absent in files written before layers could hold their last drawing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) hold: bool,
    /// Absent in files written before reference layers existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) reference: bool,
    /// Absent in files written before cameras existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) camera: bool,
    /// Absent in files written before outline colors existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) outline: Option<[u8; 3]>,
    /// How opaque the stage draws the layer, in percent; absent when it is 100, and in files
    /// written before transparent layers existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) view_opacity: Option<u8>,
    /// Absent in files written before sounds existed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) cues: Vec<CueWire>,
    /// The layer's effect graph; absent when it has none, and in files written before effects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) effects: Option<super::effects::EffectsWire>,
    /// How the layer is mixed with those under it (`LayerBlend::name`); absent when Normal, and
    /// in files written before blend modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) blend: Option<String>,
    /// Absent in files written before raster layers, and on a vector layer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) raster: bool,
    /// Absent in files written before layers could be muted, and on a layer that plays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) muted: bool,
    /// Absent in files written before solo layers, and on a layer that is not solo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) solo: bool,
    pub(super) spans: Vec<SpanWire>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct TimelineWire {
    pub(super) layers: Vec<LayerWire>,
}

impl TimelineWire {
    pub(super) fn of(timeline: &Timeline) -> Self {
        let layers = timeline
            .layers()
            .iter()
            .map(|layer| LayerWire {
                id: layer.id().as_uuid().to_string(),
                name: layer.name().to_owned(),
                visible: layer.is_visible(),
                locked: layer.is_locked(),
                mask: layer.is_mask(),
                folder: layer.is_folder(),
                guide: layer.is_guide(),
                hold: layer.is_hold(),
                reference: layer.is_reference(),
                camera: layer.is_camera(),
                outline: layer.outline().map(|c| [c.r, c.g, c.b]),
                view_opacity: (layer.view_opacity() < 100).then_some(layer.view_opacity()),
                parent: layer.parent().map(|p| p.as_uuid().to_string()),
                link: super::link::LinkWire::of(layer.link()),
                effects: layer.effects().map(super::effects::EffectsWire::of),
                blend: (!layer.blend().is_normal()).then(|| layer.blend().name().to_owned()),
                raster: layer.is_raster(),
                muted: layer.is_muted(),
                solo: layer.is_solo(),
                cues: layer.cues().iter().map(CueWire::of).collect(),
                spans: layer
                    .spans()
                    .iter()
                    .map(|span| SpanWire {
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
                    })
                    .collect(),
            })
            .collect();
        Self { layers }
    }

    pub(super) fn build(self) -> Result<Timeline, StorageError> {
        let mut layers = Vec::with_capacity(self.layers.len());
        for layer in self.layers {
            let mut spans = Vec::with_capacity(layer.spans.len());
            for span in layer.spans {
                let duration = NonZeroU32::new(span.duration)
                    .ok_or_else(|| StorageError::Corrupt("zero-length span".into()))?;
                let content = build_content(span.content)?;
                let extras = span
                    .extras
                    .into_iter()
                    .map(build_content)
                    .collect::<Result<Vec<_>, _>>()?;
                let tween = match span.tween {
                    TweenWire::None => Tween::None,
                    TweenWire::Linear => Tween::Linear,
                    TweenWire::Shape => Tween::Shape,
                };
                spans.push(
                    FrameSpan::new(span.start, duration, content)
                        .with_extras(extras)?
                        .with_tween(tween)
                        .with_ease(span.ease)
                        .with_interp(
                            span.interp
                                .as_ref()
                                .map(super::interp::InterpWire::build)
                                .transpose()?,
                        )
                        .with_property_eases(
                            span.eases
                                .as_ref()
                                .map(super::interp::EasesWire::build)
                                .transpose()?,
                        )
                        .with_mark(span.mark.map(|[r, g, b]| Rgba8::opaque(r, g, b)))
                        .with_deformer(span.deformer.map(|d| d.build()).transpose()?),
                );
            }
            let cues = layer
                .cues
                .iter()
                .map(|c| {
                    Ok(SoundCue::new(c.start, SoundId::from_uuid(uuid(&c.sound)?))
                        .trimmed(c.trim())
                        .stretched(c.stretch()?))
                })
                .collect::<Result<Vec<_>, StorageError>>()?;
            let effects = layer
                .effects
                .map(super::effects::EffectsWire::build)
                .transpose()?;
            let blend = match layer.blend.as_deref() {
                None => LayerBlend::Normal,
                Some(name) => LayerBlend::parse(name).ok_or_else(|| {
                    StorageError::Corrupt(format!("unknown blend mode \"{name}\""))
                })?,
            };
            layers.push(
                Layer::new(LayerId::from_uuid(uuid(&layer.id)?), layer.name, spans)?
                    .with_effects(effects)
                    .with_blend(blend)
                    .with_raster(layer.raster)
                    .with_muted(layer.muted)
                    .with_solo(layer.solo)
                    .with_visible(layer.visible)
                    .with_locked(layer.locked)
                    .with_mask(layer.mask)
                    .with_folder(layer.folder)
                    .with_guide(layer.guide)
                    .with_hold(layer.hold)
                    .with_reference(layer.reference)
                    .with_camera(layer.camera)
                    .with_outline(layer.outline.map(|[r, g, b]| Rgba8::opaque(r, g, b)))
                    .with_view_opacity(layer.view_opacity.unwrap_or(100))
                    .with_parent(
                        layer
                            .parent
                            .as_deref()
                            .map(uuid)
                            .transpose()?
                            .map(LayerId::from_uuid),
                    )
                    .with_link(layer.link.map(super::link::LinkWire::build).transpose()?)
                    .with_cues(cues)
                    .map_err(|error| StorageError::Corrupt(error.to_string()))?,
            );
        }
        Ok(Timeline::new(layers))
    }
}

pub(super) fn cap_name(cap: Cap) -> &'static str {
    match cap {
        Cap::Butt => "butt",
        Cap::Round => "round",
        Cap::Square => "square",
    }
}

pub(super) fn join_name(join: Join) -> &'static str {
    match join {
        Join::Round => "round",
        Join::Bevel => "bevel",
        Join::Miter => "miter",
    }
}

pub(super) fn cap_from(name: Option<&str>) -> Result<Cap, StorageError> {
    match name {
        None | Some("round") => Ok(Cap::Round),
        Some("butt") => Ok(Cap::Butt),
        Some("square") => Ok(Cap::Square),
        Some(other) => Err(StorageError::Corrupt(format!("unknown line cap {other:?}"))),
    }
}

pub(super) fn join_from(name: Option<&str>) -> Result<Join, StorageError> {
    match name {
        None | Some("round") => Ok(Join::Round),
        Some("bevel") => Ok(Join::Bevel),
        Some("miter") => Ok(Join::Miter),
        Some(other) => Err(StorageError::Corrupt(format!(
            "unknown line join {other:?}"
        ))),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn a_span_saved_before_interpolation_loads_with_its_ease_and_none() {
        let old = r#"{"tween":"Linear","ease":-40,"start":0,"duration":3,"content":"Empty"}"#;
        let wire: SpanWire = serde_json::from_str(old).expect("old span");
        assert!(wire.interp.is_none());
        assert_eq!(wire.ease, -40);
        assert!(wire.mark.is_none(), "and unmarked");
    }

    #[test]
    fn an_unknown_family_is_corrupt_not_a_panic() {
        let wire = super::super::interp::InterpWire {
            interpolation: "wobble".into(),
            easing: "in".into(),
            handle_kind: "auto".into(),
            handles: [0.0; 4],
            params: [1.0, 1.0, 0.3],
        };
        assert!(matches!(wire.build(), Err(StorageError::Corrupt(_))));
    }
}
