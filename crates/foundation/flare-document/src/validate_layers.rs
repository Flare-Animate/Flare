//! The checks on special layers: cameras, effects and armatures.

use crate::validate::{Diagnostic, timelines};
use crate::{Document, Timeline};

/// A scene has at most one camera layer, which holds only camera keyframes, and a symbol has
/// none.
pub(crate) fn validate_cameras(document: &Document, out: &mut Vec<Diagnostic>) {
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
pub(crate) fn validate_effects(document: &Document, out: &mut Vec<Diagnostic>) {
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
pub(crate) fn validate_armatures(document: &Document, out: &mut Vec<Diagnostic>) {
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
