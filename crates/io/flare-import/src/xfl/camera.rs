//! The camera layer of a scene: a `layerType="camera"` layer whose keyframes each hold a
//! `__Camera__` instance. Its matrix is the camera: the translation is the point of the scene
//! the camera looks at, and the scale is the reciprocal of the zoom (a larger camera rectangle
//! shows more). The rotation is the angle of the x axis. The reading follows fla-viewer's
//! native-camera code (MIT), which follows Animate's HTML5 runtime; see docs/FLASH-FORMATS.md.

use std::num::NonZeroU32;

use flare_core::{DocumentPoint, LayerId};
use flare_document::{Camera, Content, FrameSpan, Layer, Tween};

use crate::xml::Node;

use super::*;

/// The symbol Animate names its camera by.
const CAMERA_SYMBOL: &str = "__Camera__";

/// Skew or unequal scale in a camera's matrix, beyond this, is not kept.
const SKEW_TOLERANCE: f64 = 1e-3;

impl Importer {
    /// The camera layer of a scene, or `None` when none of its keyframes holds a camera. A
    /// keyframe without a camera is left out (the stage is then shown as drawn there).
    pub(super) fn camera_layer(&mut self, layer: &Node, name: &str, place: &str) -> Option<Layer> {
        let id = LayerId::new();
        let mut spans: Vec<FrameSpan> = Vec::new();
        let frames = layer
            .child("frames")
            .into_iter()
            .flat_map(|f| f.children_named("DOMFrame"));
        for frame in frames {
            let Some(index) = frame.attr("index").and_then(|v| v.parse::<u32>().ok()) else {
                continue;
            };
            let duration = frame
                .attr("duration")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(1);
            let Some(duration) = NonZeroU32::new(duration) else {
                continue;
            };
            let here = format!("{place} / frame {index}");
            for child in frame.children.iter().filter(|c| c.name != "elements") {
                self.note(
                    Severity::Unsupported,
                    &here,
                    format!("<{}> on a camera keyframe is not imported", child.name),
                );
            }
            let Some(camera) = self.camera_in(frame, &here) else {
                self.note(
                    Severity::Info,
                    &here,
                    "a keyframe with no camera is left out; the stage is shown as drawn there",
                );
                continue;
            };
            let tween = match frame.attr("tweenType") {
                Some("motion") => Tween::Linear,
                None | Some("none") => Tween::None,
                Some(other) => {
                    self.note(
                        Severity::Unsupported,
                        &here,
                        format!("{other} tweens of the camera are not imported"),
                    );
                    Tween::None
                }
            };
            spans.push(FrameSpan::new(index, duration, Content::Camera(camera)).with_tween(tween));
        }
        if spans.is_empty() {
            self.note(
                Severity::Unsupported,
                place,
                "a camera layer with no camera is not imported",
            );
            return None;
        }
        Layer::new(id, name, spans).ok().map(|made| {
            made.with_camera(true)
                .with_visible(bool_attr(layer, "visible", true))
                .with_locked(bool_attr(layer, "locked", false))
        })
    }

    /// The camera a keyframe holds. Other elements on a camera layer are reported and not
    /// imported.
    fn camera_in(&mut self, frame: &Node, here: &str) -> Option<Camera> {
        let mut found = None;
        for element in frame
            .child("elements")
            .into_iter()
            .flat_map(|e| e.children.iter())
        {
            let is_camera = element.name == "DOMSymbolInstance"
                && element.attr("libraryItemName") == Some(CAMERA_SYMBOL);
            if !is_camera {
                self.note(
                    Severity::Unsupported,
                    here,
                    format!("<{}> on a camera layer is not imported", element.name),
                );
                continue;
            }
            if found.is_some() {
                self.note(
                    Severity::Unsupported,
                    here,
                    "a keyframe holds one camera; the others are not imported",
                );
                continue;
            }
            found = self.camera_of(element, here);
        }
        found
    }

    fn camera_of(&mut self, instance: &Node, here: &str) -> Option<Camera> {
        let matrix = instance
            .child("matrix")
            .and_then(|m| m.child("Matrix"))
            .map_or_else(|| Matrix::IDENTITY, Matrix::from_node);
        let Some(matrix) = matrix else {
            self.note(
                Severity::Unsupported,
                here,
                "a camera with a malformed matrix is skipped",
            );
            return None;
        };
        let scale = matrix.a.hypot(matrix.b);
        let skewed = (matrix.a - matrix.d).abs() > SKEW_TOLERANCE * scale.max(1.0)
            || (matrix.b + matrix.c).abs() > SKEW_TOLERANCE * scale.max(1.0);
        if skewed {
            self.note(
                Severity::Warning,
                here,
                "the camera is skewed or scaled unevenly; Flare keeps its overall zoom and turn",
            );
        }
        let centre = DocumentPoint::new(matrix.tx, matrix.ty).ok();
        let zoom = if scale > 0.0 { Some(1.0 / scale) } else { None };
        let rotation = matrix.b.atan2(matrix.a);
        let camera = match (centre, zoom) {
            (Some(centre), Some(zoom)) => Camera::new(centre, zoom, rotation).ok(),
            _ => None,
        };
        if camera.is_none() {
            self.note(
                Severity::Unsupported,
                here,
                "a camera with a zoom outside the range Flare shows is skipped",
            );
        }
        camera
    }
}

#[derive(Debug, Clone, Copy)]
struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl Matrix {
    const IDENTITY: Option<Matrix> = Some(Matrix {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    });

    /// A `<Matrix>`: any attribute Animate leaves out is its identity value. `None` when one is
    /// present but is not a finite number.
    fn from_node(node: &Node) -> Option<Matrix> {
        let field = |key: &str, default: f64| -> Option<f64> {
            match node.attr(key) {
                None => Some(default),
                Some(text) => text.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
            }
        };
        Some(Matrix {
            a: field("a", 1.0)?,
            b: field("b", 0.0)?,
            c: field("c", 0.0)?,
            d: field("d", 1.0)?,
            tx: field("tx", 0.0)?,
            ty: field("ty", 0.0)?,
        })
    }
}
