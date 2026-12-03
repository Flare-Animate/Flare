use std::collections::{HashMap, HashSet};

use flare_core::{BitmapId, InstanceId, LayerId, SceneId, ShapeId, SoundId, SymbolId};
use thiserror::Error;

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

fn timelines(document: &Document) -> impl Iterator<Item = &Timeline> {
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

/// A scene has at most one camera layer, which holds only camera keyframes, and a symbol has
/// none.
fn validate_cameras(document: &Document, out: &mut Vec<Diagnostic>) {
    use crate::Content;
    fn check(timeline: &Timeline, allowed: bool, out: &mut Vec<Diagnostic>) -> usize {
        let mut cameras = 0;
        for layer in timeline.layers() {
            let keyframes = layer
                .spans()
                .iter()
                .any(|s| matches!(s.content(), Content::Camera(_)));
            if layer.is_camera() {
                cameras += 1;
                if !allowed {
                    out.push(Diagnostic::CameraInSymbol(layer.id()));
                }
                if layer.is_mask() || layer.is_guide() || layer.is_folder() {
                    out.push(Diagnostic::CameraConflict(layer.id()));
                }
                if layer
                    .spans()
                    .iter()
                    .any(|s| !matches!(s.content(), Content::Camera(_) | Content::Empty))
                {
                    out.push(Diagnostic::CameraContent(layer.id()));
                }
            } else if keyframes {
                out.push(Diagnostic::CameraKeyframesElsewhere(layer.id()));
            }
        }
        cameras
    }
    for scene in &document.scenes {
        if check(&scene.timeline, true, out) > 1 {
            out.push(Diagnostic::TooManyCameras(scene.id));
        }
    }
    for symbol in &document.symbols {
        check(&symbol.timeline, false, out);
        // A reference layer is drawn on a scene's stage only, so inside a symbol it would
        // vanish without a word.
        for layer in symbol.timeline.layers().iter().filter(|l| l.is_reference()) {
            out.push(Diagnostic::ReferenceInSymbol(layer.id()));
        }
    }
}

/// Effects are on a scene's drawn layers: a mask, guide, camera or folder draws nothing of its
/// own to run them over, and a symbol's layers are drawn inside its instances, where a layer's
/// effects are not run (yet).
fn validate_effects(document: &Document, out: &mut Vec<Diagnostic>) {
    for scene in &document.scenes {
        for layer in scene.timeline.layers() {
            if layer.effects().is_some()
                && (layer.is_mask() || layer.is_guide() || layer.is_camera() || layer.is_folder())
            {
                out.push(Diagnostic::EffectsOnSpecialLayer(layer.id()));
            }
        }
    }
    for symbol in &document.symbols {
        for layer in symbol.timeline.layers() {
            if layer.effects().is_some() {
                out.push(Diagnostic::EffectsInSymbol(layer.id()));
            }
        }
    }
}

/// An armature layer holds poses of one rig and nothing else, and is drawn: not a mask or a
/// guide (a camera layer holds only cameras, which is checked with the camera).
fn validate_armatures(document: &Document, out: &mut Vec<Diagnostic>) {
    use crate::Content;
    for timeline in timelines(document) {
        for layer in timeline.layers() {
            let mut rig: Option<&crate::Armature> = None;
            let mut other = false;
            for span in layer.spans() {
                match span.content() {
                    Content::Armature(armature) => match rig {
                        None => rig = Some(armature),
                        Some(first) if !first.same_rig(armature) => {
                            out.push(Diagnostic::ArmatureRigsDiffer(layer.id()));
                            break;
                        }
                        Some(_) => {}
                    },
                    Content::Empty => {}
                    _ => other = true,
                }
            }
            if rig.is_none() || layer.is_camera() {
                continue;
            }
            if layer.is_mask() || layer.is_guide() {
                out.push(Diagnostic::ArmatureOnSpecialLayer(layer.id()));
            }
            if other {
                out.push(Diagnostic::ArmatureLayerMixed(layer.id()));
            }
        }
    }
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
