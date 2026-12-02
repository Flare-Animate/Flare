//! The pictures read from a video as one batch: each distinct picture joins the bitmap library
//! once, and a Graphic symbol marked as the video shows them one to a frame (a picture that
//! repeats is held, not stored again). Brought to the stage, an instance of the symbol, fitted to
//! the stage and playing once, also sits on a new layer at the bottom of the scene for as many
//! frames as there are pictures; brought to the library, the symbol waits there to be placed.

use std::collections::HashMap;
use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{BitmapId, InstanceId, LayerId, SceneId, SymbolId, Transform2D};
use flare_document::{
    Bitmap, BitmapError, BitmapInstance, Content, Document, FrameSpan, Instance, Layer,
    MAX_BITMAPS, MAX_TOTAL_BITMAP_BYTES, PlayMode, Playback, Symbol, SymbolKind, Timeline,
    VideoSource,
};
use glamx::{DAffine2, DVec2};

use super::{Plan, SoundOutcome, Soundtrack, TooLarge, VideoRefusal};
use crate::common::{SpanRef, scene_timeline};
use crate::library::{MAX_SYMBOL_NAME_CHARS, free_symbol_name};

/// Where [`place`] puts the video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// On a new layer at the bottom of `scene`, whose keyframe starts at `frame`.
    Stage { scene: SceneId, frame: u32 },
    /// In the library only, to be placed on the timeline later.
    Library,
}

/// What [`place`] made.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub commands: Vec<Command>,
    /// The new layer, at the bottom of the scene, when the video went to the stage.
    pub layer: Option<LayerId>,
    /// The Graphic symbol holding the pictures.
    pub symbol: SymbolId,
    /// The instance of it, as an element of the layer's one keyframe, when on the stage.
    pub at: Option<SpanRef>,
    /// Frames of the timeline the video takes: one per picture read.
    pub frames: u32,
    /// Pictures added to the library: those read, less the ones that repeat.
    pub distinct: usize,
    /// Each picture's size in pixels.
    pub size: (u32, u32),
    /// What became of the video's sound.
    pub sound: SoundOutcome,
}

/// The pictures of `plan` read from the video file called `file`, as a symbol called `name`,
/// brought to `to`, with the video's sound when `soundtrack` holds one that can be kept. Fewer
/// pictures than the plan said is normal (a movie's length is rounded); each must be the plan's
/// size.
pub fn place(
    document: &Document,
    to: Destination,
    name: &str,
    file: &str,
    plan: &Plan,
    pictures: Vec<Vec<u8>>,
    soundtrack: Soundtrack,
) -> Result<Placed, VideoRefusal> {
    if let Destination::Stage { scene, .. } = to {
        scene_timeline(document, scene).ok_or(VideoRefusal::NoSuchScene)?;
    }
    if pictures.is_empty() {
        return Err(VideoRefusal::NoPictures);
    }
    let (w, h) = plan.size;
    let expected = u64::from(w) * u64::from(h) * 4;
    if let Some(index) = pictures.iter().position(|p| p.len() as u64 != expected) {
        return Err(VideoRefusal::WrongSize { index });
    }
    let frames = u32::try_from(pictures.len()).map_err(|_| too_many(pictures.len(), document))?;
    let name = short_name(name);
    let library = library(
        document,
        &name,
        (w, h),
        plan.settings.photo_quality,
        pictures,
    )?;
    let (sound, sound_outcome) = super::sound::keep(document, &name, soundtrack);
    let source = VideoSource::new(file, plan.settings.rate)
        .or_else(|_| VideoSource::new(&name, plan.settings.rate))
        .map_err(|e| VideoRefusal::Build(e.to_string()))?
        .with_sound(sound_outcome.sound());
    let symbol = video_symbol(document, &name, &library.order)?.with_video(Some(source));
    let symbol_id = symbol.id();
    let distinct = library.added.len();
    let mut commands: Vec<Command> = library.added.into_iter().map(Command::AddBitmap).collect();
    commands.extend(sound.map(Command::AddSound));
    commands.push(Command::AddSymbol(symbol));
    let Destination::Stage { scene, frame } = to else {
        return Ok(Placed {
            commands,
            layer: None,
            symbol: symbol_id,
            at: None,
            frames,
            distinct,
            size: plan.size,
            sound: sound_outcome,
        });
    };
    let instance = Instance::new(
        InstanceId::new(),
        symbol_id,
        fit_to_stage(document, plan.size)?,
    )
    .with_playback(Playback {
        mode: PlayMode::PlayOnce,
        first_frame: 0,
    });
    let duration = NonZeroU32::new(frames).ok_or(VideoRefusal::NoPictures)?;
    let layer_id = LayerId::new();
    let layer = Layer::new(
        layer_id,
        &*name,
        vec![FrameSpan::new(frame, duration, Content::Instance(instance))],
    )
    .map_err(|e| VideoRefusal::Build(e.to_string()))?
    .with_view_opacity(plan.settings.opacity);
    commands.push(Command::AddLayer { scene, layer });
    Ok(Placed {
        commands,
        layer: Some(layer_id),
        symbol: symbol_id,
        at: Some(SpanRef {
            layer: layer_id,
            start: frame,
            element: 0,
        }),
        frames,
        distinct,
        size: plan.size,
        sound: sound_outcome,
    })
}

/// A name short enough to number in the library ("clip 2") and never blank.
fn short_name(name: &str) -> String {
    let trimmed = name.trim();
    let name = if trimmed.is_empty() { "Video" } else { trimmed };
    name.chars().take(MAX_SYMBOL_NAME_CHARS - 12).collect()
}

fn too_many(pictures: usize, document: &Document) -> VideoRefusal {
    VideoRefusal::TooLarge(TooLarge::Frames {
        needed: u32::try_from(pictures).unwrap_or(u32::MAX),
        room: u32::try_from(MAX_BITMAPS.saturating_sub(document.bitmaps().len()))
            .unwrap_or(u32::MAX),
    })
}

/// The pictures for the library, and which one each frame shows.
struct Library {
    /// New pictures, in the order they are first shown.
    added: Vec<Bitmap>,
    /// The picture each frame shows, in order.
    order: Vec<BitmapId>,
}

/// Each distinct picture once: one the library already holds is shown rather than added again,
/// and the room the document has left is checked against what is really added. With a
/// `photo_quality` each is kept as a photo (a JPEG); one a JPEG would not make smaller stays
/// lossless.
fn library(
    document: &Document,
    name: &str,
    (w, h): (u32, u32),
    photo_quality: Option<u8>,
    pictures: Vec<Vec<u8>>,
) -> Result<Library, VideoRefusal> {
    let mut known: HashMap<[u8; 32], BitmapId> = document
        .bitmaps()
        .iter()
        .map(|b| (*b.content_hash(), b.id()))
        .collect();
    let (mut added, mut order) = (Vec::new(), Vec::with_capacity(pictures.len()));
    let held: u64 = document.bitmaps().iter().map(|b| b.byte_len()).sum();
    let mut bytes = held;
    for (index, rgba) in pictures.into_iter().enumerate() {
        let bitmap = Bitmap::new(
            BitmapId::new(),
            format!("{name} {:04}", index + 1),
            w,
            h,
            rgba,
        )
        .map_err(|e| VideoRefusal::Build(e.to_string()))?;
        // The same picture makes the same JPEG, so a repeat is still found by its hash.
        let bitmap = match photo_quality.map(|q| bitmap.as_photo(q)) {
            None | Some(Err(BitmapError::PhotoNotSmaller)) => bitmap,
            Some(Ok(photo)) => photo,
            Some(Err(e)) => return Err(VideoRefusal::Build(e.to_string())),
        };
        if let Some(id) = known.get(bitmap.content_hash()) {
            order.push(*id);
            continue;
        }
        bytes += bitmap.byte_len();
        if document.bitmaps().len() + added.len() >= MAX_BITMAPS {
            return Err(too_many(added.len() + 1, document));
        }
        if bytes > MAX_TOTAL_BITMAP_BYTES {
            return Err(VideoRefusal::TooLarge(TooLarge::Bytes {
                needed: bytes - held,
                room: MAX_TOTAL_BITMAP_BYTES.saturating_sub(held),
            }));
        }
        known.insert(*bitmap.content_hash(), bitmap.id());
        order.push(bitmap.id());
        added.push(bitmap);
    }
    Ok(Library { added, order })
}

/// A Graphic symbol showing `order` one picture to a frame, a picture shown on frames in a row
/// held as one keyframe.
fn video_symbol(
    document: &Document,
    name: &str,
    order: &[BitmapId],
) -> Result<Symbol, VideoRefusal> {
    let mut spans = Vec::new();
    let mut start = 0_usize;
    while start < order.len() {
        let picture = order[start];
        let run = order[start..]
            .iter()
            .take_while(|id| **id == picture)
            .count();
        let (Ok(at), Some(length)) = (
            u32::try_from(start),
            u32::try_from(run).ok().and_then(NonZeroU32::new),
        ) else {
            return Err(VideoRefusal::Build("too many frames".to_owned()));
        };
        let shown = BitmapInstance::new(InstanceId::new(), picture, Transform2D::IDENTITY);
        spans.push(FrameSpan::new(at, length, Content::Bitmap(shown)));
        start += run;
    }
    let layer =
        Layer::new(LayerId::new(), name, spans).map_err(|e| VideoRefusal::Build(e.to_string()))?;
    let free = free_symbol_name(document, |n| {
        if n == 1 {
            name.to_owned()
        } else {
            format!("{name} {n}")
        }
    });
    Ok(
        Symbol::new(SymbolId::new(), free, Timeline::new(vec![layer]))
            .with_kind(SymbolKind::Graphic),
    )
}

/// The pictures scaled to fit inside the stage, kept in proportion, and centred on it.
pub fn fit_to_stage(document: &Document, (w, h): (u32, u32)) -> Result<Transform2D, VideoRefusal> {
    let stage = document.stage();
    let (sw, sh) = (f64::from(stage.width()), f64::from(stage.height()));
    let (pw, ph) = (f64::from(w), f64::from(h));
    let scale = (sw / pw).min(sh / ph);
    let matrix = DAffine2::from_scale_angle_translation(
        DVec2::splat(scale),
        0.0,
        DVec2::new((sw - pw * scale) / 2.0, (sh - ph * scale) / 2.0),
    );
    Transform2D::new(matrix).map_err(|e| VideoRefusal::Build(e.to_string()))
}
