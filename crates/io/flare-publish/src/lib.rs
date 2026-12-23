//! Publishes a Flare document as a SWF file.
//!
//! A SWF has one timeline of characters and placements, whereas a Flare document has scenes and
//! tweens. Publishing keeps the symbols: each one becomes a sprite, defined once, and each
//! instance a placement of it, with the evaluator's own rules for where it is and which of its
//! frames shows. Tweens are baked: a motion tween becomes a position for each frame and a shape
//! tween a shape for each frame. Scenes are played one after another. The result is encoded by
//! the `swf` crate from the Ruffle project and checked in tests by playing it back with that
//! crate's reader and comparing the pictures with Flare's own render.
#![forbid(unsafe_code)]

mod bitmaps;
mod builder;
mod file;
mod html5;
mod shapes;
mod sound;

pub use file::{PublishFileError, publish_html5_to_file, publish_to_file};
pub use html5::{Html5Options, MAX_PAGE_BYTES, PublishedHtml, publish_html5};

use std::collections::HashMap;

use flare_core::ShapeId;
use flare_document::Document;
use swf::{
    Color, Compression, Fixed8, Fixed16, Header, Matrix, PlaceObject, PlaceObjectAction, Rectangle,
    Tag, Twips,
};
use thiserror::Error;

/// SWF 10: the version where `DefineShape4` and the display list used here are plain.
const SWF_VERSION: u8 = 10;
/// The most frames a SWF header can declare.
const MAX_FRAMES: u32 = u16::MAX as u32;
const MAX_STAGE_PX: u32 = 8191; // SWF rectangles are 32-bit twips; keep well inside.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    /// Published with a change in meaning.
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
}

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

/// SWF character ids are 16 bits and 0 is reserved; the top id is kept free as well.
const MAX_SHAPES: u32 = 65_534;

#[derive(Debug, Error)]
pub enum PublishError {
    #[error("the document has {0} frames; a SWF holds at most {MAX_FRAMES}")]
    TooManyFrames(u64),
    #[error("the stage is larger than {MAX_STAGE_PX} px, which a SWF cannot hold")]
    StageTooLarge,
    #[error("the document has more distinct shapes than a SWF can number (at most {MAX_SHAPES})")]
    TooManyShapes,
    #[error("a timeline has {0} layers; a SWF has depths for at most 16000")]
    TooManyLayers(usize),
    #[error("symbols hold symbols more than 32 deep")]
    SymbolsTooDeep,
    #[error(
        "bitmaps cannot be published as HTML5 yet: the document shows a bitmap on frame {frame}"
    )]
    BitmapsUnsupported { frame: u32 },
    #[error("evaluating frame {frame}: {message}")]
    Evaluate { frame: u32, message: String },
    #[error("writing the SWF: {0}")]
    Write(String),
    #[error("the page would be larger than {0} bytes")]
    PageTooLarge(usize),
}

#[derive(Debug, Clone)]
pub struct PublishOptions {
    /// Compress the file with zlib.
    pub compress: bool,
}

impl Default for PublishOptions {
    fn default() -> Self {
        Self { compress: true }
    }
}

#[derive(Debug)]
pub struct Published {
    pub bytes: Vec<u8>,
    pub frames: u32,
    /// The bytes are the movie the project was imported from, unchanged, not a rebuilt one.
    pub original: bool,
    pub diagnostics: Vec<Diagnostic>,
}

/// Pixels to twips, rounded (the library's own conversion truncates toward zero).
fn twips(pixels: f64) -> Twips {
    Twips::new(
        (pixels * f64::from(Twips::TWIPS_PER_PIXEL))
            .round()
            .clamp(-1.0e9, 1.0e9) as i32,
    )
}

fn matrix(m: glamx::DAffine2) -> Matrix {
    let [a, b, c, d, tx, ty] = m.to_cols_array();
    Matrix {
        a: Fixed16::from_f64(a),
        b: Fixed16::from_f64(b),
        c: Fixed16::from_f64(c),
        d: Fixed16::from_f64(d),
        tx: twips(tx),
        ty: twips(ty),
    }
}

/// The shapes defined so far: each distinct drawing is defined once, the first time it appears.
struct Characters {
    known: HashMap<(ShapeId, u64), Option<swf::CharacterId>>,
    next: swf::CharacterId,
    approximated: bool,
    /// A shape filled with a picture, which SWF publishing writes as its flat colour.
    pictures_flattened: bool,
    /// A shape bent by Asset Warp, written as its bent outline without its pins.
    bent: bool,
    /// Library pictures, each as the shape that shows it; `None` for one too large to write.
    pictures: HashMap<flare_core::BitmapId, Option<swf::CharacterId>>,
}

impl Characters {
    /// The next character id, for something other than a shape.
    fn take(&mut self) -> Result<swf::CharacterId, PublishError> {
        if self.next == swf::CharacterId::MAX {
            return Err(PublishError::TooManyShapes);
        }
        let id = self.next;
        self.next = self.next.saturating_add(1);
        Ok(id)
    }

    /// The shape that shows library picture `bitmap`, defining the picture the first time.
    /// `None` when it is wider or taller than a SWF can hold.
    fn picture<'a>(
        &mut self,
        tags: &mut Vec<Tag<'a>>,
        bitmap: &flare_document::Bitmap,
    ) -> Result<Option<swf::CharacterId>, PublishError> {
        if let Some(known) = self.pictures.get(&bitmap.id()) {
            return Ok(*known);
        }
        let (picture, shape) = (self.take()?, self.take()?);
        let made = bitmaps::define(bitmap, picture, shape).map(|defined| {
            tags.extend(defined);
            shape
        });
        self.pictures.insert(bitmap.id(), made);
        Ok(made)
    }

    /// The character that draws `shape`, or `None` when it draws nothing. A step of a shape
    /// tween has its shape's identity, so `phase` tells the steps apart.
    fn define<'a>(
        &mut self,
        tags: &mut Vec<Tag<'a>>,
        shape: &flare_document::Shape,
        phase: u64,
    ) -> Result<Option<swf::CharacterId>, PublishError> {
        let id = (shape.id(), phase);
        if let Some(known) = self.known.get(&id) {
            return Ok(*known);
        }
        // Character ids are 16 bits; running out must not wrap or repeat.
        if self.next == swf::CharacterId::MAX {
            return Err(PublishError::TooManyShapes);
        }
        let defined = self.next;
        self.pictures_flattened |= shape.bitmap_fill().is_some();
        self.bent |= shape.warp().is_some();
        let made = shapes::define_shape(defined, shape, &mut self.approximated);
        let assigned = made.is_some().then_some(defined);
        if let Some(shape) = made {
            self.next = self.next.saturating_add(1);
            tags.push(Tag::DefineShape(Box::new(shape)));
        }
        self.known.insert(id, assigned);
        Ok(assigned)
    }
}

/// An instance's color effect as SWF writes it: multipliers in 8.8 fixed point, offsets whole.
pub(crate) fn color_transform(color: &flare_document::ColorTransform) -> swf::ColorTransform {
    let multiply = color.multiply.map(swf::Fixed8::from_f32);
    // Offsets are validated to ±255 and blending keeps them there, so the cast cannot wrap.
    let add = color
        .add
        .map(|value| value.round().clamp(-255.0, 255.0) as i16);
    swf::ColorTransform {
        r_multiply: multiply[0],
        g_multiply: multiply[1],
        b_multiply: multiply[2],
        a_multiply: multiply[3],
        r_add: add[0],
        g_add: add[1],
        b_add: add[2],
        a_add: add[3],
    }
}

pub(crate) fn place(
    depth: u16,
    action: PlaceObjectAction,
    matrix: Option<Matrix>,
    clip_depth: Option<u16>,
    color_transform: Option<swf::ColorTransform>,
) -> Tag<'static> {
    Tag::PlaceObject(Box::new(PlaceObject {
        version: 2,
        action,
        depth,
        matrix,
        color_transform,
        ratio: None,
        name: None,
        clip_depth,
        class_name: None,
        filters: None,
        background_color: None,
        blend_mode: None,
        clip_actions: None,
        has_image: false,
        is_bitmap_cached: None,
        is_visible: None,
        amf_data: None,
    }))
}

/// Publishes `document`, scene after scene, as a SWF.
///
/// A document imported from a SWF that has not been edited since is published as that very
/// movie, byte for byte (`compress` does not apply to it); anything else is built from the
/// document.
pub fn publish_swf(
    document: &Document,
    options: &PublishOptions,
) -> Result<Published, PublishError> {
    if let Some(origin) = flare_export::lossless::unchanged_movie(document)
        && let flare_document::OriginData::Bytes(bytes) = origin.data()
    {
        let frames =
            swf::decompress_swf(&bytes[..]).map_or(0, |movie| u32::from(movie.header.num_frames()));
        return Ok(Published {
            bytes: bytes.clone(),
            frames,
            original: true,
            diagnostics: vec![Diagnostic {
                severity: Severity::Info,
                message: "unchanged since it was imported, so the original movie is written back byte for byte".into(),
            }],
        });
    }
    let mut diagnostics = Vec::new();
    let stage = document.stage();
    if stage.width() > MAX_STAGE_PX || stage.height() > MAX_STAGE_PX {
        return Err(PublishError::StageTooLarge);
    }
    let total: u64 = document
        .scenes()
        .iter()
        .map(|s| s.timeline().frame_count().max(1))
        .sum();
    let total = u32::try_from(total)
        .ok()
        .filter(|t| *t <= MAX_FRAMES)
        .ok_or(PublishError::TooManyFrames(total))?;
    if document.scenes().len() > 1 {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "a SWF has one timeline, so the scenes were played one after another".into(),
        });
    }
    diagnostics.extend(effects_note(document, "a SWF"));
    diagnostics.extend(blend_note(document, "a SWF"));
    diagnostics.push(Diagnostic {
        severity: Severity::Info,
        message:
            "tweens were baked into per-frame positions and shapes; symbols are kept as sprites"
                .into(),
    });
    if stage.background().a != 255 {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "a SWF background has no transparency; it was written opaque".into(),
        });
    }

    let mut tags: Vec<Tag<'_>> = vec![
        Tag::FileAttributes(swf::FileAttributes::empty()),
        Tag::SetBackgroundColor(Color {
            r: stage.background().r,
            g: stage.background().g,
            b: stage.background().b,
            a: 255,
        }),
    ];

    // Sounds are defined first, so shapes take the ids after them.
    let sound::Sounds {
        define: defined_sounds,
        starts: mut sound_starts,
        diagnostics: mut sound_diagnostics,
        next_character,
    } = sound::define(document, 1, sound::MAX_SAMPLES);
    diagnostics.append(&mut sound_diagnostics);
    tags.extend(defined_sounds.iter().map(sound::Defined::tag));
    let characters = Characters {
        known: HashMap::new(),
        next: next_character,
        approximated: false,
        bent: false,
        pictures_flattened: false,
        pictures: HashMap::new(),
    };
    let mut builder = builder::Builder::new(document, characters);
    let mut display = builder::Display::default();
    let mut frame_tags: Vec<Tag<'_>> = Vec::new();
    let mut frames = 0_u32;

    for scene in document.scenes() {
        let length = u32::try_from(scene.timeline().frame_count().max(1)).unwrap_or(u32::MAX);
        for frame in 0..length {
            for tag in builder.show(&mut display, scene.timeline(), frame)? {
                frame_tags.push(tag);
            }
            for start in sound_starts.remove(&frames).unwrap_or_default() {
                frame_tags.push(Tag::StartSound(start));
            }
            frame_tags.push(Tag::ShowFrame);
            frames += 1;
        }
    }
    let builder::Builder {
        defs,
        characters,
        unmasked,
        buttons,
        ..
    } = builder;
    // Everything is defined before the first frame uses it.
    tags.extend(defs);
    tags.extend(frame_tags);
    if buttons {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            message: "buttons were written as sprites showing their Up state".into(),
        });
    }
    if unmasked {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "SWF publishing writes masks of one shape; masks of several shapes, and masks inside masks, were left out, so those layers appear unmasked".into(),
        });
    }
    if characters.approximated {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            message: "SWF shapes hold only lines and quadratic curves, so cubic curves were approximated within 0.05 px".into(),
        });
    }
    if characters.bent {
        diagnostics.push(Diagnostic {
            severity: Severity::Info,
            message: "an Asset Warp was written as its bent outline; its pins are not kept".into(),
        });
    }
    if characters.pictures_flattened {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "SWF publishing does not write bitmap fills; a shape with one is written in its flat color".into(),
        });
    }

    let fps = document.frame_rate().per_second();
    if fps > 255.0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "a SWF frame rate is at most 255 fps; it was capped".into(),
        });
    }
    let header = Header {
        compression: if options.compress {
            Compression::Zlib
        } else {
            Compression::None
        },
        version: SWF_VERSION,
        stage_size: Rectangle {
            x_min: Twips::ZERO,
            x_max: twips(f64::from(stage.width())),
            y_min: Twips::ZERO,
            y_max: twips(f64::from(stage.height())),
        },
        frame_rate: Fixed8::from_f64(fps.min(255.0)),
        num_frames: u16::try_from(total).unwrap_or(u16::MAX),
    };
    let mut bytes = Vec::new();
    swf::write_swf(&header, &tags, &mut bytes).map_err(|e| PublishError::Write(e.to_string()))?;
    Ok(Published {
        original: false,
        bytes,
        frames,
        diagnostics,
    })
}
