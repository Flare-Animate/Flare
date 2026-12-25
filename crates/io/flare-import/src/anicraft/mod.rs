//! Import of AniCraft's `.anicraft` documents. The file is a versioned JSON envelope around the
//! document (see `wire.rs`); the importer reads it and builds the Flare document as one batch of
//! commands, so a file that cannot be imported changes nothing.
//!
//! What is imported: scenes, layers (names, visibility, lock, outline colour, folders, parents),
//! keyframes with their shapes (paths, solid and gradient fills, picture fills, strokes), symbol
//! instances, groups, the library's symbols and bitmaps, and the stage and frame rate. Classic
//! tweens become linear tweens and shape tweens shape tweens. Text, sounds, camera, motion paths,
//! colour effects, filters, blend modes and frame scripts are reported, not drawn. Asset Warps are kept
//! (their pins and the outline as drawn; see `element.rs`).
//!
//! Reading is bounded: the file's size, the path table, the library, the number of elements and
//! the nesting of groups and symbols all have limits, and a symbol that would hold itself is cut.

mod convert;
mod depth;
mod element;
mod path;
mod primitive;
mod warp;
mod wire;

use std::collections::{HashMap, HashSet};

use base64::Engine;
use flare_commands::{Command, apply_all};
use flare_core::{BitmapId, DocumentId, FrameRate, SceneId};
use flare_document::{Bitmap, Document, MAX_STAGE_SIDE, Scene, Stage, Timeline};

use crate::xfl::{Diagnostic, ImportError, Imported, Severity};
use convert::{Converter, MAX_SYMBOLS, rgba8};

/// The largest file read. An AniCraft file is JSON with its pictures inside; this is far above a
/// real one and far below what would exhaust memory.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// The newest envelope version this importer reads (AniCraft's format version 6).
pub const SUPPORTED_VERSION: u32 = 6;
/// The most entries the envelope's path table may hold.
const MAX_PATH_TABLE: usize = 500_000;
/// The largest side of a library picture, in pixels.
const MAX_PICTURE_SIDE: u32 = 8_192;

/// Reads an `.anicraft` document held in `bytes`; `name` is the file's name, for the notes.
pub fn import(name: &str, bytes: &[u8]) -> Result<Imported, ImportError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ImportError::TooLarge(name.to_owned()));
    }
    let envelope: wire::Envelope =
        serde_json::from_slice(bytes).map_err(|e| ImportError::Foreign(format!("{name}: {e}")))?;
    if envelope.format != "anicraft" {
        return Err(ImportError::Foreign(format!(
            "{name} is not an AniCraft document"
        )));
    }
    if envelope.version == 0 || envelope.version > SUPPORTED_VERSION {
        return Err(ImportError::Foreign(format!(
            "{name} is written as version {}; this Flare reads up to {SUPPORTED_VERSION}",
            envelope.version
        )));
    }
    let Some(doc) = envelope.document.as_ref() else {
        return Err(ImportError::Foreign(format!("{name} has no document")));
    };
    if envelope.paths.len() > MAX_PATH_TABLE {
        return Err(ImportError::Foreign(format!(
            "{name} has more than {MAX_PATH_TABLE} paths"
        )));
    }
    if doc.library.len() > MAX_SYMBOLS {
        return Err(ImportError::TooManySymbols);
    }
    let mut notes: Vec<Diagnostic> = Vec::new();
    let paths: Vec<Option<path::Parsed>> = envelope
        .paths
        .iter()
        .map(|data| path::parse_with_fingerprint(data).ok())
        .collect();

    let (stage, width_note) = stage_of(doc, name)?;
    notes.extend(width_note);
    let rate = match frame_rate(doc.stage.fps) {
        Some(rate) => rate,
        None => {
            notes.push(note(
                Severity::Warning,
                "stage",
                "the frame rate is not usable; 24 is used",
            ));
            frame_rate(24.0)
                .ok_or_else(|| ImportError::Foreign(format!("{name}: no frame rate")))?
        }
    };

    let mut conv = Converter {
        paths: &paths,
        library: HashMap::new(),
        bitmaps: HashMap::new(),
        cyclic: HashSet::new(),
        current: None,
        commands: Vec::new(),
        notes,
        elements: 0,
        nesting: 0,
        sounds: 0,
        names: HashSet::new(),
    };
    let mut bitmap_commands = Vec::new();
    for picture in &doc.bitmaps {
        let location = format!("picture {}", picture.name);
        match decode_picture(picture) {
            Ok(bitmap) => {
                conv.bitmaps.insert(picture.id, bitmap.id());
                bitmap_commands.push(Command::AddBitmap(bitmap));
            }
            Err(why) => conv.note(Severity::Unsupported, &location, why),
        }
    }
    for symbol in &doc.library {
        conv.library.insert(symbol.id, flare_core::SymbolId::new());
    }
    conv.cyclic = cycles(doc);
    for symbol in &doc.library {
        conv.library_symbol(symbol);
    }

    let scenes = scenes_of(doc);
    let first = scenes[0].0;
    let scene_commands = convert::scene_commands(&mut conv, &scenes);
    if conv.sounds > 0 || !doc.sounds.is_empty() {
        let count = doc.sounds.len().max(conv.sounds);
        conv.note(
            Severity::Unsupported,
            "sounds",
            format!(
                "{count} sound{} not imported",
                if count == 1 { " is" } else { "s are" }
            ),
        );
    }

    let base = Document::new(
        DocumentId::new(),
        rate,
        vec![Scene::new(first, scenes[0].1, Timeline::new(Vec::new()))],
        Vec::new(),
    )
    .map_err(ImportError::Invalid)?
    .with_stage(stage);
    let mut commands = vec![Command::SetStage(stage), Command::SetFrameRate(rate)];
    commands.extend(bitmap_commands);
    commands.append(&mut conv.commands);
    commands.extend(scene_commands);
    let document = apply_all(&base, commands)
        .map_err(|e| ImportError::Foreign(format!("{name}: {e}")))?
        .unwrap_or(base);
    Ok(Imported {
        document,
        diagnostics: conv.notes,
    })
}

fn note(severity: Severity, location: &str, message: &str) -> Diagnostic {
    Diagnostic {
        severity,
        location: location.to_owned(),
        message: message.to_owned(),
    }
}

/// The stage as the file has it, or the default with a note when its size is not usable.
fn stage_of(doc: &wire::Document, name: &str) -> Result<(Stage, Option<Diagnostic>), ImportError> {
    let s = &doc.stage;
    let usable =
        (1..=MAX_STAGE_SIDE).contains(&s.width) && (1..=MAX_STAGE_SIDE).contains(&s.height);
    let (width, height, warning) = if usable {
        (s.width, s.height, None)
    } else {
        (
            1280,
            720,
            Some(note(
                Severity::Warning,
                "stage",
                "the stage size is not usable; 1280 × 720 is used",
            )),
        )
    };
    let stage = Stage::new(width, height, rgba8(s.background))
        .map_err(|e| ImportError::Foreign(format!("{name}: the stage: {e}")))?;
    Ok((stage, warning))
}

/// The frame rate from AniCraft's frames per second, or `None` when it is not usable.
fn frame_rate(fps: f32) -> Option<FrameRate> {
    if !fps.is_finite() || fps <= 0.0 || fps > 1000.0 {
        return None;
    }
    FrameRate::new((f64::from(fps) * 1000.0).round() as u32, 1000).ok()
}

/// The file's scenes, each with its id and name; a file from before named scenes gets its timeline
/// as "Scene 1". A file with no scenes still opens, with one empty scene.
fn scenes_of(doc: &wire::Document) -> Vec<(SceneId, &str, &[wire::Layer])> {
    let mut out: Vec<(SceneId, &str, &[wire::Layer])> = Vec::new();
    if let Some(timeline) = &doc.timeline {
        out.push((SceneId::new(), "Scene 1", timeline.layers.as_slice()));
    }
    for scene in &doc.scenes {
        out.push((
            SceneId::new(),
            scene.name.as_str(),
            scene.timeline.layers.as_slice(),
        ));
    }
    if out.is_empty() {
        out.push((SceneId::new(), "Scene 1", &[]));
    }
    out
}

/// Decodes a library picture from its PNG bytes, within limits, into a Flare bitmap.
fn decode_picture(picture: &wire::Bitmap) -> Result<Bitmap, String> {
    if picture.width == 0
        || picture.height == 0
        || picture.width > MAX_PICTURE_SIDE
        || picture.height > MAX_PICTURE_SIDE
    {
        return Err("its size is not usable".into());
    }
    let png = base64::engine::general_purpose::STANDARD
        .decode(picture.png.as_bytes())
        .map_err(|e| format!("its PNG data is not base64: {e}"))?;
    let decoded = crate::bitmap::decode_png(&picture.name, &png).map_err(|e| e.to_string())?;
    if decoded.width != picture.width || decoded.height != picture.height {
        return Err("its PNG is not the size the file names".into());
    }
    Bitmap::new(
        BitmapId::new(),
        picture.name.clone(),
        decoded.width,
        decoded.height,
        decoded.rgba,
    )
    .map_err(|e| e.to_string())
}

/// The library symbols that would hold themselves, directly or through others. Each pair found
/// (user, used) is an instance to drop; the rest of the library is kept.
fn cycles(doc: &wire::Document) -> HashSet<(u64, u64)> {
    let mut uses: HashMap<u64, Vec<u64>> = HashMap::new();
    for symbol in &doc.library {
        let mut found = Vec::new();
        collect_uses(&symbol.timeline, &mut found);
        uses.insert(symbol.id, found);
    }
    let mut state: HashMap<u64, u8> = HashMap::new();
    let mut cut = HashSet::new();
    for symbol in &doc.library {
        visit(symbol.id, &uses, &mut state, &mut cut);
    }
    cut
}

fn visit(
    id: u64,
    uses: &HashMap<u64, Vec<u64>>,
    state: &mut HashMap<u64, u8>,
    cut: &mut HashSet<(u64, u64)>,
) {
    // 1: on the path being walked; 2: done.
    if state.get(&id).is_some() {
        return;
    }
    state.insert(id, 1);
    if let Some(targets) = uses.get(&id) {
        for &target in targets {
            match state.get(&target) {
                Some(1) => {
                    cut.insert((id, target));
                }
                Some(_) => {}
                None if uses.contains_key(&target) => visit(target, uses, state, cut),
                None => {}
            }
        }
    }
    state.insert(id, 2);
}

fn collect_uses(timeline: &wire::Timeline, out: &mut Vec<u64>) {
    for layer in &timeline.layers {
        for key in &layer.keyframes {
            for el in &key.elements {
                collect_element(el, out);
            }
        }
    }
}

fn collect_element(el: &wire::Element, out: &mut Vec<u64>) {
    let Some((variant, body)) = el.kind.as_object().and_then(|m| m.iter().next()) else {
        return;
    };
    match variant.as_str() {
        "Symbol" => {
            if let Some(id) = body.get("symbol").and_then(serde_json::Value::as_u64) {
                out.push(id);
            }
        }
        "Group" => {
            if let Some(members) = body.get("members")
                && let Ok(timeline) = serde_json::from_value::<wire::Timeline>(members.clone())
            {
                collect_uses(&timeline, out);
            }
        }
        _ => {}
    }
}
