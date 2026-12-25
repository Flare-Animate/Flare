//! Layer depth and the camera in an AniCraft document: a layer's depth, its keys and its
//! attachment, and a scene's camera layer read as the camera at each keyframe. The rules are in
//! `docs/decisions/LAYER-DEPTH.md`; the converter itself is in `convert.rs`.

use std::num::NonZeroU32;

use flare_core::{DocumentPoint, LayerId};
use flare_document::{Camera, Content, DepthKey, FrameSpan, Layer, MAX_ZOOM, MIN_ZOOM};
use serde_json::Value;

use super::convert::{Converter, tween_of};
use super::wire;
use crate::xfl::Severity;

impl Converter<'_> {
    /// A layer's depth, its keys and its attachment to the camera (`decisions/LAYER-DEPTH.md`). A
    /// set of keys that is not valid is reported and the layer keeps its one depth.
    pub(super) fn depth_of(&mut self, layer: Layer, src: &wire::Layer, here: &str) -> Layer {
        let keys: Vec<DepthKey> = src
            .depth_keys
            .iter()
            .map(|k| DepthKey::new(k.frame, f64::from(k.depth)))
            .collect();
        let layer = layer
            .with_depth(f64::from(src.depth))
            .with_attached(src.attached);
        match layer.clone().with_depth_keys(keys) {
            Ok(keyed) => keyed,
            Err(error) => {
                self.note(
                    Severity::Unsupported,
                    here,
                    format!("its depth keys are not imported: {error}"),
                );
                layer
            }
        }
    }

    /// The camera layer of a scene: one per timeline, its keyframes' camera elements read as the
    /// camera at each. A second camera layer, or one with no camera elements, is reported.
    pub(super) fn camera_layer(
        &mut self,
        src: &wire::Layer,
        here: &str,
        seen: bool,
    ) -> Option<Layer> {
        if seen {
            self.note(
                Severity::Unsupported,
                here,
                "a second camera layer is not imported; a scene has one camera",
            );
            return None;
        }
        let spans = self.camera_spans(&src.keyframes, here);
        if spans.is_empty() {
            self.note(
                Severity::Unsupported,
                here,
                "a camera layer with no camera is not imported",
            );
            return None;
        }
        self.note(
            Severity::Unsupported,
            here,
            "the camera's colour effect is not imported",
        );
        Layer::new(LayerId::new(), src.name.clone(), spans)
            .ok()
            .map(|layer| {
                layer
                    .with_camera(true)
                    .with_visible(src.visible)
                    .with_locked(src.locked)
            })
    }

    /// The camera spans of a camera layer: each keyframe's camera element is the camera at that
    /// keyframe, its point at the element's translation, its zoom at the length of its x axis and
    /// its turn the angle of that axis. A keyframe without a valid camera is skipped.
    fn camera_spans(&mut self, keyframes: &[wire::Keyframe], location: &str) -> Vec<FrameSpan> {
        let mut order: Vec<&wire::Keyframe> = keyframes.iter().collect();
        order.sort_by_key(|k| k.start);
        let mut spans = Vec::new();
        for key in order {
            let at = format!("{location} › frame {}", key.start + 1);
            let Some(duration) = NonZeroU32::new(key.duration) else {
                continue;
            };
            let Some(element) = key
                .elements
                .iter()
                .find(|e| kind_name(&e.kind) == Some("Camera"))
            else {
                continue;
            };
            let [a, b, _, _, e, f] = element.transform.m.map(f64::from);
            let zoom = a.hypot(b).clamp(MIN_ZOOM, MAX_ZOOM);
            let rotation = b.atan2(a);
            let camera = DocumentPoint::new(e, f)
                .ok()
                .and_then(|centre| Camera::new(centre, zoom, rotation).ok());
            let Some(camera) = camera else {
                self.note(
                    Severity::Unsupported,
                    &at,
                    "a camera with no valid place is skipped",
                );
                continue;
            };
            let tween = tween_of(key.tween.as_ref(), &at, self);
            spans.push(
                FrameSpan::new(key.start, duration, Content::Camera(camera)).with_tween(tween),
            );
        }
        spans
    }
}

/// The kind name of an element or layer value: a string, or the one key of an object.
fn kind_name(value: &Value) -> Option<&str> {
    match value {
        Value::String(name) => Some(name.as_str()),
        Value::Object(map) if map.len() == 1 => map.keys().next().map(String::as_str),
        _ => None,
    }
}
