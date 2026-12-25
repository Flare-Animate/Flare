use std::collections::{HashMap, HashSet};

use flare_core::{BitmapId, InstanceId, LayerId, SceneId, ShapeId, SoundId, SymbolId};
use thiserror::Error;

use crate::validate_layers::{validate_armatures, validate_cameras, validate_effects};

use crate::{
    Anchor, Content, Document, MAX_ATTACHMENTS, MAX_BITMAPS, MAX_MODEL_ASSETS, MAX_RIG_ASSETS,
    MAX_SHADER_ASSETS, MAX_SOUNDS, MAX_TOTAL_BITMAP_BYTES, MAX_TOTAL_SOUND_BYTES, Timeline,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Diagnostic {
    #[error("duplicate scene id {0:?}")]
    DuplicateScene(SceneId),
    #[error("duplicate symbol id {0:?}")]
    DuplicateSymbol(SymbolId),
    #[error("duplicate layer id {0:?}")]
    DuplicateLayer(LayerId),
    #[error("duplicate instance id {0:?}")]
    DuplicateInstance(InstanceId),
    #[error("duplicate shape id {0:?}")]
    DuplicateShape(ShapeId),
    #[error("instance {instance:?} references missing symbol {symbol:?}")]
    DanglingSymbol {
        instance: InstanceId,
        symbol: SymbolId,
    },
    #[error("symbol {0:?} contains itself, directly or indirectly")]
    SymbolCycle(SymbolId),
    #[error("an attachment is anchored to {0:?}, which does not exist")]
    DanglingAttachment(Anchor),
    #[error("the document has more than {MAX_ATTACHMENTS} attachments")]
    TooManyAttachments,
    #[error("duplicate sound id {0:?}")]
    DuplicateSound(SoundId),
    #[error("the document has more than {MAX_SOUNDS} sounds")]
    TooManySounds,
    #[error("the sounds together are larger than {MAX_TOTAL_SOUND_BYTES} bytes")]
    SoundsTooLarge,
    #[error("layer {layer:?} is in {parent:?}, which is not a folder above it")]
    BadFolderParent { layer: LayerId, parent: LayerId },
    #[error("folder {0:?} has frames; a folder only groups other layers")]
    FolderWithContent(LayerId),
    #[error("layer {0:?} is a motion guide and also a mask or a folder")]
    GuideConflict(LayerId),
    #[error("layer {0:?} is a camera and also a mask, a guide or a folder")]
    CameraConflict(LayerId),
    #[error("layer {0:?} is a camera but holds something other than camera keyframes")]
    CameraContent(LayerId),
    #[error("layer {0:?} holds camera keyframes but is not a camera layer")]
    CameraKeyframesElsewhere(LayerId),
    #[error("layer {0:?} is a camera inside a symbol; only a scene has a camera")]
    CameraInSymbol(LayerId),
    #[error(
        "layer {0:?} is a reference layer inside a symbol; a reference picture is drawn on a scene's stage only, so it would never show there"
    )]
    ReferenceInSymbol(LayerId),
    #[error("scene {0:?} has more than one camera layer")]
    TooManyCameras(SceneId),
    #[error("layer {0:?} holds an armature but is a mask or a guide")]
    ArmatureOnSpecialLayer(LayerId),
    #[error("layer {0:?} holds an armature and other things; an armature layer holds only poses")]
    ArmatureLayerMixed(LayerId),
    #[error("the keyframes of armature layer {0:?} are not all one rig")]
    ArmatureRigsDiffer(LayerId),
    #[error("a cue on layer {layer:?} plays sound {sound:?}, which is not in the document")]
    DanglingSound { layer: LayerId, sound: SoundId },
    #[error("the video {symbol:?} plays sound {sound:?}, which is not in the document")]
    DanglingVideoSound { symbol: SymbolId, sound: SoundId },
    #[error("the game description: {0}")]
    Game(#[from] flare_game::GameError),
    #[error(
        "layer {0:?} has effects but is a mask, a guide, a camera or a folder; effects go on a layer that is drawn"
    )]
    EffectsOnSpecialLayer(LayerId),
    #[error("layer {0:?} has effects inside a symbol; effects are on a scene's layers")]
    EffectsInSymbol(LayerId),
    #[error("duplicate bitmap id {0:?}")]
    DuplicateBitmap(BitmapId),
    #[error("a document holds at most {MAX_BITMAPS} bitmaps")]
    TooManyBitmaps,
    #[error("the stop-motion session shows bitmap {0:?}, which is not in the document")]
    DanglingStopFrame(BitmapId),
    #[error("a document holds at most {MAX_RIG_ASSETS} rigs")]
    TooManyRigs,
    #[error("symbol {0:?} has more than one rig")]
    DuplicateRig(SymbolId),
    #[error("a rig is for symbol {0:?}, which is not in the document")]
    DanglingRig(SymbolId),
    #[error("a document holds at most {MAX_MODEL_ASSETS} mannequin models")]
    TooManyModelAssets,
    #[error("mannequin model name {0:?} is duplicated")]
    DuplicateModelAsset(String),
    #[error("a document holds at most {MAX_SHADER_ASSETS} shader graphs")]
    TooManyShaderAssets,
    #[error("shader graph asset name {0:?} is duplicated")]
    DuplicateShaderAsset(String),
    #[error("a document holds at most {MAX_TOTAL_BITMAP_BYTES} bytes of bitmaps")]
    BitmapsTooLarge,
    #[error("layer {layer:?} shows bitmap {bitmap:?}, which is not in the document")]
    DanglingBitmap { layer: LayerId, bitmap: BitmapId },
    #[error("layer {layer:?} fills a shape with bitmap {bitmap:?}, which is not in the document")]
    DanglingFillBitmap { layer: LayerId, bitmap: BitmapId },
}

pub(crate) fn validate_stop_motion(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if let Some(session) = &document.stop_motion {
        let known: HashSet<BitmapId> = document.bitmaps.iter().map(|b| b.id()).collect();
        for frame in session.frames() {
            if !known.contains(&frame.bitmap()) {
                out.push(Diagnostic::DanglingStopFrame(frame.bitmap()));
            }
        }
    }
    out
}

pub(crate) fn validate_rig_assets(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if document.rig_assets.len() > MAX_RIG_ASSETS {
        out.push(Diagnostic::TooManyRigs);
    }
    let mut seen = HashSet::with_capacity(document.rig_assets.len());
    for rig in &document.rig_assets {
        if !seen.insert(rig.symbol()) {
            out.push(Diagnostic::DuplicateRig(rig.symbol()));
        }
        if !document.symbols.iter().any(|s| s.id == rig.symbol()) {
            out.push(Diagnostic::DanglingRig(rig.symbol()));
        }
    }
    out
}

pub(crate) fn validate_model_assets(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if document.model_assets.len() > MAX_MODEL_ASSETS {
        out.push(Diagnostic::TooManyModelAssets);
    }
    let mut names = HashSet::with_capacity(document.model_assets.len());
    for asset in &document.model_assets {
        if !names.insert(asset.name()) {
            out.push(Diagnostic::DuplicateModelAsset(asset.name().to_owned()));
        }
    }
    out
}

pub(crate) fn validate_shader_assets(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if document.shader_assets.len() > MAX_SHADER_ASSETS {
        out.push(Diagnostic::TooManyShaderAssets);
    }
    let mut names = HashSet::with_capacity(document.shader_assets.len());
    for asset in &document.shader_assets {
        if !names.insert(asset.name()) {
            out.push(Diagnostic::DuplicateShaderAsset(asset.name().to_owned()));
        }
    }
    out
}

/// Every entity an attachment can hang off.
pub(crate) fn anchors(document: &Document) -> HashSet<Anchor> {
    let mut set = HashSet::from([Anchor::Document]);
    set.extend(document.scenes.iter().map(|s| Anchor::Scene(s.id)));
    set.extend(document.symbols.iter().map(|s| Anchor::Symbol(s.id)));
    for timeline in timelines(document) {
        set.extend(timeline.layers().iter().map(|l| Anchor::Layer(l.id())));
    }
    set
}

pub(crate) fn validate_attachments(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if document.attachments.len() > MAX_ATTACHMENTS {
        out.push(Diagnostic::TooManyAttachments);
    }
    let live = anchors(document);
    for attachment in &document.attachments {
        if !live.contains(&attachment.anchor()) {
            out.push(Diagnostic::DanglingAttachment(attachment.anchor()));
        }
    }
    out
}

pub(crate) fn validate_bitmaps(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if document.bitmaps.len() > MAX_BITMAPS {
        out.push(Diagnostic::TooManyBitmaps);
    }
    let total: u64 = document.bitmaps.iter().map(|b| b.byte_len()).sum();
    if total > MAX_TOTAL_BITMAP_BYTES {
        out.push(Diagnostic::BitmapsTooLarge);
    }
    let mut ids = HashSet::with_capacity(document.bitmaps.len());
    for bitmap in &document.bitmaps {
        if !ids.insert(bitmap.id()) {
            out.push(Diagnostic::DuplicateBitmap(bitmap.id()));
        }
    }
    for timeline in timelines(document) {
        for layer in timeline.layers() {
            for span in layer.spans() {
                for content in span.elements() {
                    if let Content::Bitmap(instance) = content
                        && !ids.contains(&instance.bitmap())
                    {
                        out.push(Diagnostic::DanglingBitmap {
                            layer: layer.id(),
                            bitmap: instance.bitmap(),
                        });
                    }
                    if let Content::Shape(shape) = content
                        && let Some(fill) = shape.bitmap_fill()
                        && !ids.contains(&fill.bitmap())
                    {
                        out.push(Diagnostic::DanglingFillBitmap {
                            layer: layer.id(),
                            bitmap: fill.bitmap(),
                        });
                    }
                }
            }
        }
    }
    out
}

pub(crate) fn validate_sounds(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if document.sounds.len() > MAX_SOUNDS {
        out.push(Diagnostic::TooManySounds);
    }
    let total: usize = document.sounds.iter().map(|s| s.data().len()).sum();
    if total > MAX_TOTAL_SOUND_BYTES {
        out.push(Diagnostic::SoundsTooLarge);
    }
    let mut ids = HashSet::with_capacity(document.sounds.len());
    for sound in &document.sounds {
        if !ids.insert(sound.id()) {
            out.push(Diagnostic::DuplicateSound(sound.id()));
        }
    }
    for timeline in timelines(document) {
        for layer in timeline.layers() {
            for cue in layer.cues() {
                if !ids.contains(&cue.sound) {
                    out.push(Diagnostic::DanglingSound {
                        layer: layer.id(),
                        sound: cue.sound,
                    });
                }
            }
        }
    }
    for symbol in &document.symbols {
        if let Some(sound) = symbol.video().and_then(crate::VideoSource::sound)
            && !ids.contains(&sound)
        {
            out.push(Diagnostic::DanglingVideoSound {
                symbol: symbol.id(),
                sound,
            });
        }
    }
    out
}

pub(crate) fn timelines(document: &Document) -> impl Iterator<Item = &Timeline> {
    document
        .scenes
        .iter()
        .map(|scene| &scene.timeline)
        .chain(document.symbols.iter().map(|symbol| &symbol.timeline))
}

pub(crate) fn validate(document: &Document) -> Vec<Diagnostic> {
    let mut out = Vec::new();

    let mut scenes = HashSet::new();
    for scene in &document.scenes {
        if !scenes.insert(scene.id) {
            out.push(Diagnostic::DuplicateScene(scene.id));
        }
    }
    let mut symbols = HashSet::new();
    for symbol in &document.symbols {
        if !symbols.insert(symbol.id) {
            out.push(Diagnostic::DuplicateSymbol(symbol.id));
        }
    }

    // Sized up front: the sets hold every layer and shape id in the document, and growing them
    // by doubling rehashed them several times over on every edit.
    let layer_count: usize = timelines(document).map(|t| t.layers().len()).sum();
    let mut layers = HashSet::with_capacity(layer_count);
    let mut shapes = HashSet::with_capacity(layer_count);
    let mut instances = HashSet::new();
    for timeline in timelines(document) {
        for (position, layer) in timeline.layers().iter().enumerate() {
            if !layers.insert(layer.id()) {
                out.push(Diagnostic::DuplicateLayer(layer.id()));
            }
            if layer.is_guide() && (layer.is_mask() || layer.is_folder()) {
                out.push(Diagnostic::GuideConflict(layer.id()));
            }
            if layer.is_folder() && (!layer.spans().is_empty() || layer.is_mask()) {
                out.push(Diagnostic::FolderWithContent(layer.id()));
            }
            // A folder sits above what it holds, so a parent is always an earlier layer and
            // folders cannot contain themselves, directly or around a loop.
            if let Some(parent) = layer.parent() {
                let above = timeline.layers()[..position]
                    .iter()
                    .any(|l| l.id() == parent && l.is_folder());
                if !above {
                    out.push(Diagnostic::BadFolderParent {
                        layer: layer.id(),
                        parent,
                    });
                }
            }
        }
        for shape in timeline.shapes() {
            if !shapes.insert(shape.id()) {
                out.push(Diagnostic::DuplicateShape(shape.id()));
            }
        }
        for layer in timeline.layers() {
            // Every keyframe of an armature layer carries the same instances (it is one rig in
            // several poses), so they are counted once, from the first.
            let mut rig_counted = false;
            for element in layer.spans().iter().flat_map(crate::FrameSpan::elements) {
                if matches!(element, crate::Content::Armature(_)) {
                    if rig_counted {
                        continue;
                    }
                    rig_counted = true;
                }
                for instance in element.instances() {
                    if !instances.insert(instance.id()) {
                        out.push(Diagnostic::DuplicateInstance(instance.id()));
                    }
                    if !symbols.contains(&instance.symbol()) {
                        out.push(Diagnostic::DanglingSymbol {
                            instance: instance.id(),
                            symbol: instance.symbol(),
                        });
                    }
                }
            }
        }
    }

    validate_cameras(document, &mut out);
    validate_effects(document, &mut out);
    validate_armatures(document, &mut out);
    out.extend(find_cycles(document));
    out
}

/// Depth-first search over symbol containment; reports each symbol that is on a cycle.
fn find_cycles(document: &Document) -> Vec<Diagnostic> {
    let edges: HashMap<SymbolId, Vec<SymbolId>> = document
        .symbols
        .iter()
        .map(|symbol| {
            (
                symbol.id,
                symbol.timeline.instances().map(|i| i.symbol()).collect(),
            )
        })
        .collect();

    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    let mut marks: HashMap<SymbolId, Mark> = HashMap::new();
    let mut on_cycle = Vec::new();

    // Explicit stack: containment depth comes from untrusted input, so no recursion.
    for start in document.symbols.iter().map(|symbol| symbol.id) {
        if marks.contains_key(&start) {
            continue;
        }
        let mut stack = vec![(start, 0usize)];
        marks.insert(start, Mark::Visiting);
        while let Some((node, next)) = stack.pop() {
            let children = edges.get(&node).map(Vec::as_slice).unwrap_or_default();
            let Some(&child) = children.get(next) else {
                marks.insert(node, Mark::Done);
                continue;
            };
            stack.push((node, next + 1));
            match marks.get(&child) {
                Some(Mark::Visiting) => {
                    if !on_cycle.contains(&child) {
                        on_cycle.push(child);
                    }
                }
                Some(Mark::Done) => {}
                None if edges.contains_key(&child) => {
                    marks.insert(child, Mark::Visiting);
                    stack.push((child, 0));
                }
                None => {}
            }
        }
    }
    on_cycle.into_iter().map(Diagnostic::SymbolCycle).collect()
}

impl Document {
    /// Whether a shape here has a fill an older build would misread or drop: a radial gradient,
    /// more than two stops, a spread other than pad, or a bitmap fill. The project file is written
    /// at a newer version when it does, so an older build refuses it by name.
    /// Whether a shape or a bitmap is bent by Asset Warp, which needs a newer file.
    pub fn uses_warp(&self) -> bool {
        timelines(self).any(|timeline| {
            timeline.layers().iter().any(|layer| {
                layer.spans().iter().any(|span| {
                    span.elements().any(|content| match content {
                        Content::Shape(shape) => shape.warp().is_some(),
                        Content::Bitmap(picture) => picture.warp().is_some(),
                        _ => false,
                    })
                })
            })
        })
    }

    /// Whether a shape's stroke varies in width, which needs `WIDTH_SCHEMA_VERSION` to read.
    pub fn uses_width(&self) -> bool {
        timelines(self).any(|timeline| {
            timeline.layers().iter().any(|layer| {
                layer.spans().iter().any(|span| {
                    span.elements().any(|content| matches!(content, Content::Shape(shape) if shape.width().is_some()))
                })
            })
        })
    }

    /// Whether a shape is a live Rectangle or Oval Primitive, which needs `PRIMITIVE_SCHEMA_VERSION`
    /// to read: an older build would draw the outline and forget its corners and angles.
    pub fn uses_primitives(&self) -> bool {
        timelines(self).any(|timeline| {
            timeline.layers().iter().any(|layer| {
                layer.spans().iter().any(|span| {
                    span.elements().any(|content| {
                        matches!(content, Content::Shape(shape) if shape.live_primitive().is_some())
                    })
                })
            })
        })
    }

    /// Whether a shape tween holds shape hints, which need `HINTS_SCHEMA_VERSION` to read.
    pub fn uses_hints(&self) -> bool {
        timelines(self).any(|timeline| {
            timeline
                .layers()
                .iter()
                .any(|layer| layer.spans().iter().any(|span| !span.hints().is_empty()))
        })
    }

    pub fn uses_newer_fills(&self) -> bool {
        timelines(self).any(|timeline| {
            timeline.layers().iter().any(|layer| {
                layer.spans().iter().any(|span| {
                    span.elements()
                        .any(|content| matches!(content, Content::Shape(shape) if shape.needs_newer_fill()))
                })
            })
        })
    }
}
