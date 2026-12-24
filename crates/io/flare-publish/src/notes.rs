//! The notes a publish makes about what a format cannot keep: effects, blend modes and strokes that
//! vary in width. Each names the layers it found, so the report says where.

use flare_document::Document;

use crate::{Diagnostic, Severity};

/// Most layer names a note about layer effects lists before it says how many more there are.
const NAMED_LAYERS: usize = 5;

/// The note that `format` drew the layers with effects without them, naming the first few;
/// `None` when no layer's effects change its picture. Effects are pixels and these formats are
/// vectors, so they are not baked in silently.
pub(crate) fn effects_note(document: &Document, format: &str) -> Option<Diagnostic> {
    layers_note(
        document,
        // Keyframes frozen for export have their effects drawn in already.
        |l| {
            l.effects().is_some_and(|g| !g.is_identity())
                && l.spans()
                    .iter()
                    .any(|s| !s.frozen().is_some_and(|f| f.effects_drawn()))
        },
        |listed| {
            format!(
                "{format} holds no layer effects, so these layers were drawn without them: {listed}; export a video, GIF or PNG sequence to keep them"
            )
        },
    )
}

/// The note that `format` drew the layers with a blend mode as Normal, naming the first few;
/// `None` when every layer blends normally.
pub(crate) fn blend_note(document: &Document, format: &str) -> Option<Diagnostic> {
    layers_note(
        document,
        |l| !l.blend().is_normal(),
        |listed| {
            format!(
                "{format} does not mix layers by blend mode, so these layers were drawn as Normal: {listed}; export a video, GIF or PNG sequence to keep them"
            )
        },
    )
}

/// A warning naming the layers with a stroke that varies in width, which these formats write at
/// its nominal width; `None` when there is none.
pub(crate) fn width_note(document: &Document, format: &str) -> Option<Diagnostic> {
    layers_note(
        document,
        |l| {
            l.spans().iter().any(|span| {
                span.elements().any(|content| matches!(content, flare_document::Content::Shape(shape) if shape.width().is_some() && shape.outlined_for_export().width().is_some()))
            })
        },
        |listed| {
            format!(
                "{format} writes a stroke that varies in width at its nominal width, so these layers' strokes are not tapered: {listed}; export SVG, a PNG sequence or a video to keep the widths"
            )
        },
    )
}

/// A warning naming the first few layers `wanted` picks, worded by `message`; `None` when it
/// picks none.
fn layers_note(
    document: &Document,
    wanted: impl Fn(&flare_document::Layer) -> bool,
    message: impl FnOnce(&str) -> String,
) -> Option<Diagnostic> {
    let names: Vec<&str> = document
        .scenes()
        .iter()
        .flat_map(|s| s.timeline().layers())
        .filter(|l| wanted(l))
        .map(flare_document::Layer::name)
        .collect();
    if names.is_empty() {
        return None;
    }
    let mut listed = names
        .iter()
        .take(NAMED_LAYERS)
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > NAMED_LAYERS {
        listed.push_str(&format!(" and {} more", names.len() - NAMED_LAYERS));
    }
    Some(Diagnostic {
        severity: Severity::Warning,
        message: message(&listed),
    })
}
