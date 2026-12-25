//! Frames, layers and timelines.

use flare_document::{Anchor, Attachment, Content, FrameSpan, Layer, Placement, Timeline, Tween};

use super::*;

pub(super) struct Ctx<'a> {
    pub(super) names: &'a Names,
    pub(super) notes: Vec<Diagnostic>,
    pub(super) approximated: bool,
    /// Source data kept by the importer, and which of it has been written back.
    pub(super) attachments: &'a [Attachment],
    pub(super) used: Vec<bool>,
}

impl<'a> Ctx<'a> {
    /// The unused attachments on `anchor` whose placement satisfies `wanted`, marked as
    /// used. Malformed ones are reported and skipped rather than written.
    pub(super) fn take(
        &mut self,
        anchor: Anchor,
        wanted: impl Fn(Placement) -> bool,
        place: &str,
    ) -> Vec<&'a str> {
        let mut out = Vec::new();
        for (index, attachment) in self.attachments.iter().enumerate() {
            if self.used[index] || attachment.anchor() != anchor || !wanted(attachment.placement())
            {
                continue;
            }
            self.used[index] = true;
            if attachment.format() != "xfl" {
                self.notes.push(Diagnostic {
                    severity: Severity::Warning,
                    location: place.to_owned(),
                    message: format!(
                        "preserved source data in the unknown format {:?} was not written",
                        attachment.format()
                    ),
                });
                continue;
            }
            if well_formed(attachment.content()) {
                out.push(attachment.content());
            } else {
                self.notes.push(Diagnostic {
                    severity: Severity::Warning,
                    location: place.to_owned(),
                    message: "preserved source data is not well-formed XML and was not written"
                        .into(),
                });
            }
        }
        out
    }
}

pub(super) fn write_frame(
    out: &mut Xml,
    span: &FrameSpan,
    layer: Anchor,
    depth: Option<f64>,
    place: &str,
    ctx: &mut Ctx<'_>,
) {
    let mut attrs = vec![
        a("index", span.start()),
        a("duration", span.duration().get()),
    ];
    match (span.tween(), span.content()) {
        (Tween::Linear, Content::Instance(_) | Content::Camera(_)) => {
            attrs.push(a("tweenType", "motion"));
        }
        (Tween::Shape, Content::Shape(_)) => attrs.push(a("tweenType", "shape")),
        _ => {}
    }
    if span.tween() != Tween::None && span.ease() != 0 {
        attrs.push(a("acceleration", span.ease()));
    }
    if let Some(depth) = depth {
        attrs.push(a("frameZDepth", num(depth)));
    }
    out.open("DOMFrame", attrs);
    if !span.hints().is_empty() {
        super::hints::write_hints(out, span.hints());
    }
    out.open("elements", []);
    // Animate keeps every element of a keyframe in the one <elements>, bottom to top.
    for element in span.elements() {
        match element {
            Content::Empty => {}
            Content::Instance(instance) => write_instance(out, instance, ctx.names),
            // XFL names a bitmap by a library item and an embedded image file, which the
            // document does not carry in that form yet.
            Content::Bitmap(bitmap) => super::bitmaps::write_instance(
                out,
                bitmap,
                &ctx.names.bitmaps,
                &format!("frame {}", span.start()),
                &mut ctx.notes,
            ),
            Content::Camera(camera) => super::camera::write_camera(out, camera),
            // The bones are not written: each pose becomes its instances where it puts them.
            Content::Armature(armature) => {
                for (joint, placed) in armature.joints().iter().zip(armature.placements()) {
                    let instance = joint.instance();
                    match flare_core::Transform2D::new(placed) {
                        Ok(transform) => {
                            let posed = flare_document::Instance::new(
                                instance.id(),
                                instance.symbol(),
                                transform,
                            )
                            .with_playback(instance.playback());
                            write_instance(out, &posed, ctx.names);
                        }
                        Err(_) => write_instance(out, instance, ctx.names),
                    }
                }
            }
            Content::Shape(shape) => {
                let Ctx {
                    notes,
                    approximated,
                    ..
                } = ctx;
                write_shape(out, shape, place, notes, approximated, &ctx.names.bitmaps);
            }
        }
    }
    let frame = span.start();
    for xml in ctx.take(layer, |p| p == Placement::FrameElement { frame }, place) {
        out.raw(xml);
    }
    out.close("elements");
    for xml in ctx.take(layer, |p| p == Placement::FrameExtra { frame }, place) {
        out.raw(xml);
    }
    out.close("DOMFrame");
}

/// `mask_parent` is the output index of the mask layer that masks this one, if any, and
/// `folder_parent` that of the folder it sits in. XFL has one parent index per layer, so a layer
/// that is both masked and in a folder keeps its folder.
pub(super) fn write_layer(
    out: &mut Xml,
    layer: &Layer,
    mask_parent: Option<usize>,
    folder_parent: Option<usize>,
    place: &str,
    ctx: &mut Ctx<'_>,
) {
    let mut attrs = vec![a("name", layer.name())];
    if layer.view_opacity() < 100 {
        // A view aid only: nothing drawn changes, but the setting is not kept.
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: format!(
                "the layer is shown at {}% while editing; XFL has no place for that, so it opens opaque",
                layer.view_opacity()
            ),
        });
    }
    if layer.effects().is_some_and(|g| !g.is_identity()) {
        // Animate keeps filters on each instance, not a graph on the layer.
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: "the layer's effects are not written to XFL, so it opens without them".into(),
        });
    }
    if !layer.blend().is_normal() {
        // Animate keeps a blend mode on a movie clip instance, not on a layer.
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: format!(
                "the layer's {} blend mode is not written to XFL, so it opens as Normal",
                layer.blend().label()
            ),
        });
    }
    let marked = layer.spans().iter().filter(|s| s.mark().is_some()).count();
    if marked > 0 {
        // A timeline aid only, like the opacity above: nothing drawn changes.
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: format!(
                "{marked} keyframe(s) are marked with a color; XFL has no place for that, so they open unmarked"
            ),
        });
    }
    if layer.is_raster() {
        // Its pictures are written as bitmaps like any other; only the kind is lost.
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: "Animate has no raster layers, so the layer opens as an ordinary layer holding its pictures".into(),
        });
    }
    if layer
        .spans()
        .iter()
        .any(|s| matches!(s.content(), Content::Armature(_)))
    {
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: "the bones are not written to XFL; each pose was written as its instances \
                      where the pose puts them, held until the next"
                .into(),
        });
    }
    let bent = |c: &Content| matches!(c, Content::Instance(i) if i.deformer().is_some());
    if layer
        .spans()
        .iter()
        .any(|s| s.deformer().is_some() || s.elements().any(bent))
    {
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: "Animate cannot read Flare's deformers, so the artwork they bend was \
                      written as it is without them"
                .into(),
        });
    }
    if layer.link().is_some() {
        ctx.notes.push(Diagnostic {
            severity: Severity::Warning,
            location: format!("{place} / layer \"{}\"", layer.name()),
            message: "Flare's layer parenting is not written to XFL: the layer was written \
                      where its own keyframes put it, without following its parent layer"
                .into(),
        });
    }
    if layer.is_camera() {
        attrs.push(a("layerType", "camera"));
    } else if layer.is_folder() {
        attrs.push(a("layerType", "folder"));
        if let Some(parent) = folder_parent {
            attrs.push(a("parentLayerIndex", parent));
        }
    } else if layer.is_guide() {
        attrs.push(a("layerType", "guide"));
        if let Some(parent) = folder_parent {
            attrs.push(a("parentLayerIndex", parent));
        }
    } else if layer.is_mask() {
        // Animate keeps mask layers locked; the layers they mask point back at them.
        attrs.push(a("layerType", "mask"));
        attrs.push(a("locked", "true"));
    } else if let Some(parent) = folder_parent {
        attrs.push(a("parentLayerIndex", parent));
        if mask_parent.is_some() {
            ctx.notes.push(Diagnostic {
                severity: Severity::Warning,
                location: format!("{place} / layer \"{}\"", layer.name()),
                message: "a layer in a folder cannot also be masked in XFL; the mask was dropped"
                    .into(),
            });
        }
    } else if let Some(parent) = mask_parent {
        attrs.push(a("parentLayerIndex", parent));
    }
    if layer.is_attached() {
        attrs.push(a("attachedToCamera", "true"));
    }
    if let Some(color) = layer.outline() {
        attrs.push(a("color", hex(color)));
    }
    if !layer.is_visible() {
        attrs.push(a("visible", "false"));
    }
    if layer.is_locked() && !layer.is_mask() {
        attrs.push(a("locked", "true"));
    }
    out.open("DOMLayer", attrs);
    out.open("frames", []);
    let here = format!("{place} / layer \"{}\"", layer.name());
    if layer.spans().is_empty() {
        // Animate requires every layer to have a frame; keep the layer alive on re-import.
        if !layer.is_folder() {
            ctx.notes.push(Diagnostic {
                severity: Severity::Info,
                location: here.clone(),
                message: "an empty layer was written with one empty frame".into(),
            });
        }
        out.open("DOMFrame", [a("index", 0), a("duration", 1)]);
        out.open("elements", []);
        let anchor = Anchor::Layer(layer.id());
        for xml in ctx.take(anchor, |p| p == Placement::FrameElement { frame: 0 }, &here) {
            out.raw(xml);
        }
        out.close("elements");
        for xml in ctx.take(anchor, |p| p == Placement::FrameExtra { frame: 0 }, &here) {
            out.raw(xml);
        }
        out.close("DOMFrame");
    }
    let mut cursor = 0_u64;
    for span in layer.spans() {
        if u64::from(span.start()) > cursor {
            let gap = u64::from(span.start()) - cursor;
            ctx.notes.push(Diagnostic {
                severity: Severity::Warning,
                location: here.clone(),
                message: format!(
                    "a gap of {gap} frame(s) before frame {} became empty frames",
                    span.start()
                ),
            });
            out.open("DOMFrame", [a("index", cursor), a("duration", gap)]);
            out.empty("elements", []);
            out.close("DOMFrame");
        }
        for message in super::depth::unwritten_changes(layer, span) {
            ctx.notes.push(Diagnostic {
                severity: Severity::Warning,
                location: format!("{here} / frame {}", span.start()),
                message: message.into(),
            });
        }
        let depth = if super::depth::takes_depth(layer) {
            super::depth::frame_depth(layer, span.start())
        } else {
            None
        };
        write_frame(out, span, Anchor::Layer(layer.id()), depth, &here, ctx);
        cursor = span.end();
    }
    out.close("frames");
    out.close("DOMLayer");
}

pub(super) fn write_timeline(
    out: &mut Xml,
    name: &str,
    timeline: &Timeline,
    place: &str,
    owner: Anchor,
    ctx: &mut Ctx<'_>,
) {
    let mut attrs = vec![a("name", name)];
    // Animate records whether the camera and layer depth are on; a file with neither says nothing.
    if timeline.layers().iter().any(|l| l.is_camera()) {
        attrs.push(a("cameraLayerEnabled", "true"));
    }
    if timeline
        .layers()
        .iter()
        .any(|l| l.is_attached() || l.has_depth())
    {
        attrs.push(a("layerDepthEnabled", "true"));
    }
    out.open("DOMTimeline", attrs);
    out.open("layers", []);
    let count = timeline.layers().len();
    // Layers written so far, kept ones included: a mask is referred to by this index.
    let mut written = 0_usize;
    let mut mask_index: Option<usize> = None;
    // Where each layer went in the output, for folders to be referred to by.
    let mut indexes: std::collections::HashMap<flare_core::LayerId, usize> =
        std::collections::HashMap::new();
    for (position, layer) in timeline.layers().iter().enumerate() {
        // Whole layers that were kept go back at their original index among the layers.
        let at =
            |p: Placement| matches!(p, Placement::LayerAt { index } if index as usize == position);
        for xml in ctx.take(owner, at, place) {
            out.raw(xml);
            written += 1;
        }
        // A reference (a mannequin to draw over) is for the stage only, not in the file.
        if layer.is_reference() {
            continue;
        }
        // A mask masks, and a motion guide guides, the layer directly below it in the document;
        // XFL points the layer below at either by index.
        let parent = mask_index.take();
        let folder = layer.parent().and_then(|id| indexes.get(&id).copied());
        indexes.insert(layer.id(), written);
        // Animate has no holding past a layer's last keyframe, so the hold is written out.
        let held = layer.with_hold_written(timeline.frame_count());
        write_layer(
            out,
            held.as_ref().unwrap_or(layer),
            parent,
            folder,
            place,
            ctx,
        );
        if layer.is_mask() || layer.is_guide() {
            mask_index = Some(written);
        }
        written += 1;
    }
    // Any whose index lies beyond the layers there are now go last.
    let after = |p: Placement| matches!(p, Placement::LayerAt { index } if index as usize >= count);
    for xml in ctx.take(owner, after, place) {
        out.raw(xml);
    }
    out.close("layers");
    out.close("DOMTimeline");
}
