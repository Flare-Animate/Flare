//! Timelines, layers and frames.

use crate::xml::Node;
use flare_core::LayerId;
use flare_document::{Anchor, Content, FrameSpan, Layer, Placement, Timeline, Tween};

use super::*;

impl Importer {
    pub(super) fn timeline(&mut self, timeline: &Node, location: &str, owner: Anchor) -> Timeline {
        let Some(layers_node) = timeline.child("layers") else {
            return Timeline::default();
        };
        let mut layers: Vec<Layer> = Vec::new();
        // Folders seen so far, by the index children refer to them by.
        let mut folders: std::collections::HashMap<usize, LayerId> =
            std::collections::HashMap::new();
        // Motion guides by source index: the layer below one points at it, which needs no note.
        let mut guides: std::collections::HashSet<usize> = std::collections::HashSet::new();
        // Only a scene has a camera. Animate ignores a camera or depth that is switched off, so
        // those are left as they are: a camera layer is kept as source data, depths are not read.
        let scene = matches!(owner, Anchor::Scene(_));
        let camera_on = timeline.attr("cameraLayerEnabled") != Some("false");
        let depth_on = timeline.attr("layerDepthEnabled") != Some("false");
        let mut has_camera = false;
        for (source_index, layer) in layers_node.children_named("DOMLayer").enumerate() {
            let name = layer.attr("name").unwrap_or("Layer");
            let outline = layer.attr("color").and_then(|c| super::color_from(c, None));
            let place = format!("{location} / layer \"{name}\"");
            let parent = layer
                .attr("parentLayerIndex")
                .and_then(|v| v.parse::<usize>().ok())
                .and_then(|i| folders.get(&i).copied());
            match layer.attr("layerType") {
                None | Some("normal") => {}
                Some("guide") => {
                    // A motion guide: its frames are imported like any layer's and the layer is
                    // marked, so the layer below it follows its path.
                    guides.insert(source_index);
                    let first = layers.len();
                    self.layer(layer, name, &place, false, &mut layers);
                    for made in &mut layers[first..] {
                        *made = made
                            .clone()
                            .with_guide(true)
                            .with_parent(parent)
                            .with_outline(outline)
                            .with_attached(bool_attr(layer, "attachedToCamera", false));
                    }
                    continue;
                }
                Some("folder") => {
                    let id = LayerId::new();
                    if let Ok(folder) = Layer::new(id, name, Vec::new()) {
                        folders.insert(source_index, id);
                        layers.push(
                            folder
                                .with_folder(true)
                                .with_parent(parent)
                                .with_outline(outline)
                                .with_visible(bool_attr(layer, "visible", true))
                                .with_locked(bool_attr(layer, "locked", false))
                                .with_attached(bool_attr(layer, "attachedToCamera", false)),
                        );
                    }
                    continue;
                }
                Some("camera") => {
                    let index = u32::try_from(source_index).unwrap_or(u32::MAX);
                    let imported = if !scene {
                        self.note(
                            Severity::Unsupported,
                            &place,
                            "a camera in a symbol is not imported; only a scene has a camera",
                        );
                        None
                    } else if !camera_on {
                        self.note(
                            Severity::Info,
                            &place,
                            "the camera is switched off in this file, so its layer was kept as source data",
                        );
                        None
                    } else if has_camera {
                        self.note(
                            Severity::Unsupported,
                            &place,
                            "a second camera layer is not imported; a scene has one camera",
                        );
                        None
                    } else {
                        self.camera_layer(layer, name, &place)
                    };
                    match imported {
                        Some(made) => {
                            has_camera = true;
                            layers.push(made);
                        }
                        None => {
                            self.keep(owner, Placement::LayerAt { index }, layer.to_xml(), &place);
                        }
                    }
                    continue;
                }
                Some(other) => {
                    self.note(
                        Severity::Unsupported,
                        &place,
                        format!("{other} layers are not imported; the layer was skipped"),
                    );
                    let index = u32::try_from(source_index).unwrap_or(u32::MAX);
                    self.keep(owner, Placement::LayerAt { index }, layer.to_xml(), &place);
                    continue;
                }
            }
            let points_at_guide = layer
                .attr("parentLayerIndex")
                .and_then(|v| v.parse::<usize>().ok())
                .is_some_and(|i| guides.contains(&i));
            if layer.attr("parentLayerIndex").is_some() && parent.is_none() && !points_at_guide {
                self.note(
                    Severity::Info,
                    &place,
                    "membership of something other than a folder is not kept",
                );
            }
            let first = layers.len();
            self.layer(layer, name, &place, depth_on, &mut layers);
            let attached = bool_attr(layer, "attachedToCamera", false);
            for made in &mut layers[first..] {
                if parent.is_some() {
                    *made = made.clone().with_parent(parent);
                }
                if outline.is_some() {
                    *made = made.clone().with_outline(outline);
                }
                if attached {
                    *made = made.clone().with_attached(true);
                }
            }
        }
        Timeline::new(layers)
    }

    /// Imports one DOMLayer. A keyframe may hold several elements; they stay together in one span,
    /// drawn in the order the file lists them (bottom to top), as Animate keeps them.
    pub(super) fn layer(
        &mut self,
        layer: &Node,
        name: &str,
        place: &str,
        depth_on: bool,
        out: &mut Vec<Layer>,
    ) {
        let mut spans: Vec<FrameSpan> = Vec::new();
        // Each keyframe's depth as the file has it, by its first frame: the value and whether it
        // is a motion tween.
        let mut depth_of: std::collections::HashMap<u32, (f64, bool)> =
            std::collections::HashMap::new();
        // The layer owns what could not be imported from it.
        let first_id = LayerId::new();
        let frames = layer
            .child("frames")
            .into_iter()
            .flat_map(|f| f.children_named("DOMFrame"));
        for frame in frames {
            let Some(index) = frame.attr("index").and_then(|v| v.parse::<u32>().ok()) else {
                self.note(
                    Severity::Unsupported,
                    place,
                    "a frame without a valid index was skipped",
                );
                continue;
            };
            let duration = match frame.attr("duration") {
                None => 1,
                Some(text) => match text.parse::<u32>() {
                    Ok(n) if n >= 1 => n,
                    _ => {
                        self.note(
                            Severity::Unsupported,
                            place,
                            format!(
                                "frame {index} has an invalid duration {text:?} and was skipped"
                            ),
                        );
                        continue;
                    }
                },
            };
            let Some(duration) = std::num::NonZeroU32::new(duration) else {
                continue;
            };
            let here = format!("{place} / frame {index}");
            let spot = Spot {
                layer: first_id,
                frame: index,
            };
            self.frame_extras(frame, &here, spot);
            if let Some(text) = frame.attr("frameZDepth") {
                let z = if depth_on {
                    self.frame_depth(text, &here)
                } else {
                    0.0
                };
                let motion = frame.attr("tweenType") == Some("motion");
                depth_of.insert(index, (z, motion));
            }
            let contents = frame
                .child("elements")
                .map(|e| self.elements(e, &here, spot))
                .unwrap_or_default();
            let contents = if contents.is_empty() {
                vec![Content::Empty]
            } else {
                contents
            };
            // A motion object on one instance is sampled into a keyframe per frame; when that is
            // not possible the linear tween below is kept, and the reason is noted there.
            if let ("motion object", [Content::Instance(instance)]) = (
                frame.attr("tweenType").unwrap_or_default(),
                contents.as_slice(),
            ) && let Some(sampled) = self.motion_spans(frame, instance, index, duration, &here)
            {
                spans.extend(sampled);
                continue;
            }
            let (tween, ease) = self.tween_for(frame, &contents, &here);
            let hints = self.frame_hints(frame, tween, &here);
            let mut contents = contents.into_iter();
            let Some(first) = contents.next() else {
                continue;
            };
            let extras: Vec<Content> = contents.collect();
            // A tween of a keyframe of several elements is the first element's; the others are
            // held.
            let mut span = FrameSpan::new(index, duration, first)
                .with_tween(tween)
                .with_ease(ease);
            if !extras.is_empty() {
                if tween != Tween::None {
                    self.note(
                        Severity::Info,
                        &here,
                        "a tween of a keyframe of several elements moves the first; the others are held",
                    );
                }
                let count = extras.len() + 1;
                span = match span.clone().with_extras(extras) {
                    Ok(many) => many,
                    Err(error) => {
                        self.note(
                            Severity::Unsupported,
                            &here,
                            format!("{count} elements could not share a keyframe ({error}); only the first was imported"),
                        );
                        span
                    }
                };
            }
            if !hints.is_empty() {
                span = match span.clone().with_hints(hints) {
                    Ok(hinted) => hinted,
                    Err(error) => {
                        self.note(
                            Severity::Unsupported,
                            &here,
                            format!("its shape hints were not imported ({error})"),
                        );
                        span
                    }
                };
            }
            spans.push(span);
        }
        let visible = bool_attr(layer, "visible", true);
        let locked = bool_attr(layer, "locked", false);
        // A layer none of whose frames could be read stays out, as it always did.
        if spans.is_empty() {
            return;
        }
        if !depth_on && !depth_of.is_empty() {
            self.note(
                Severity::Info,
                place,
                "layer depth is switched off in this file, so its frame depths were not applied",
            );
        }
        let marks: Vec<super::depth::Mark> = spans
            .iter()
            .map(|span| {
                let (depth, motion) = depth_of.get(&span.start()).copied().unwrap_or((0.0, false));
                super::depth::Mark {
                    start: span.start(),
                    duration: span.duration().get(),
                    motion,
                    depth,
                }
            })
            .collect();
        let keys = super::depth::depth_keys(marks);
        match Layer::new(first_id, name, spans) {
            Ok(l) => {
                let made = l.with_visible(visible).with_locked(locked);
                match made.clone().with_depth_keys(keys) {
                    Ok(keyed) => out.push(keyed),
                    Err(error) => {
                        self.note(
                            Severity::Unsupported,
                            place,
                            format!("its depth keys are not imported: {error}"),
                        );
                        out.push(made);
                    }
                }
            }
            Err(_) => self.note(
                Severity::Unsupported,
                place,
                "frames overlap; the layer was skipped",
            ),
        }
    }

    pub(super) fn frame_extras(&mut self, frame: &Node, place: &str, spot: Spot) {
        for child in &frame.children {
            let (severity, message) = match child.name.as_str() {
                "elements" => continue,
                // Read into the keyframe's shape hints (see `frame_hints`), not kept as source.
                "morphHintsList" => continue,
                // A shape tween's MorphShape is Animate's cache of the morph and its hints, which
                // are read into the span (see `frame_hints`); Animate rebuilds the cache on save.
                "MorphShape" if frame.attr("tweenType") == Some("shape") => continue,
                "Actionscript" => (Severity::Unsupported, "frame scripts are not imported"),
                "sound" | "DOMSound" => (Severity::Unsupported, "frame sounds are not imported"),
                "tweens" => (
                    Severity::Unsupported,
                    "motion-tween property editors are not imported",
                ),
                // The curves are sampled by motion_spans; the element stays as source data.
                "Motion" | "motionObjectXML" => {
                    self.keep(
                        Anchor::Layer(spot.layer),
                        Placement::FrameExtra { frame: spot.frame },
                        child.to_xml(),
                        place,
                    );
                    continue;
                }
                other => {
                    self.note(
                        Severity::Info,
                        place,
                        format!("<{other}> is kept as source data"),
                    );
                    self.keep(
                        Anchor::Layer(spot.layer),
                        Placement::FrameExtra { frame: spot.frame },
                        child.to_xml(),
                        place,
                    );
                    continue;
                }
            };
            self.note(severity, place, message);
            self.keep(
                Anchor::Layer(spot.layer),
                Placement::FrameExtra { frame: spot.frame },
                child.to_xml(),
                place,
            );
        }
        if frame.attr("name").is_some() {
            self.note(Severity::Info, place, "frame labels are not imported");
        }
    }

    /// The tween a keyframe asks for, and its easing (XFL's `acceleration`, -100 to 100).
    pub(super) fn tween_for(
        &mut self,
        frame: &Node,
        contents: &[Content],
        place: &str,
    ) -> (Tween, i8) {
        let ease = frame
            .attr("acceleration")
            .and_then(|a| a.trim().parse::<f64>().ok())
            .filter(|a| a.is_finite())
            .map_or(0, |a| a.round().clamp(-100.0, 100.0) as i8);
        match (frame.attr("tweenType"), contents.first()) {
            (None | Some("none"), _) => (Tween::None, 0),
            // A motion object is the same linear transform tween with its curves in the file.
            (Some("motion" | "motion object"), Some(Content::Instance(_))) => (Tween::Linear, ease),
            (Some("motion" | "motion object"), _) => {
                self.note(
                    Severity::Unsupported,
                    place,
                    "only instance transforms can be tweened",
                );
                (Tween::None, 0)
            }
            (Some("shape"), Some(Content::Shape(_))) => (Tween::Shape, ease),
            (Some("shape"), _) => {
                self.note(
                    Severity::Unsupported,
                    place,
                    "a shape tween needs a drawn shape here; it was not imported",
                );
                (Tween::None, 0)
            }
            (Some(other), _) => {
                self.note(
                    Severity::Unsupported,
                    place,
                    format!("{other} tweens are not imported"),
                );
                (Tween::None, 0)
            }
        }
    }
}
