//! The pictures, videos and sounds a document holds, as the Library's Media section lists them, and
//! putting them on the timeline as clips, as a video editor does: dropped on a layer's row at a
//! frame, or below the layers onto a new one, fitted to the stage. A clip on the timeline is an
//! ordinary keyframe: it is moved by dragging it, its end is trimmed by its right edge, and its
//! start by [`trim_start`], which keeps the clip's end where it is and starts the video later in.
//!
//! A video is a Graphic symbol of its pictures marked with where they came from
//! (`Symbol::video`); an image is a bitmap of the library that no video shows. The desktop app,
//! the browser build, `flare media` and the MCP server all list, add and place through here.

mod audio;
mod place;
mod sound_cut;
mod trim;

pub use audio::{add_sound, move_cue, stretch_cue, takes_sound, trim_cue};
pub use place::{
    Placed, Track, add_and_place, clip_frames, move_on_timeline, move_to_new_layer, place,
    takes_clips,
};
pub use sound_cut::{cue_at, remove_cue, split_cue};
pub use trim::{trim, trim_start};

use flare_core::{BitmapId, FrameRate, SoundId, SymbolId};
use flare_document::{
    Bitmap, BitmapError, Content, Document, MAX_BITMAPS, MAX_SOUNDS, MAX_TOTAL_BITMAP_BYTES, Symbol,
};
use std::collections::HashSet;
use thiserror::Error;

use flare_commands::Command;

/// A picture, a video or a sound in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetId {
    Image(BitmapId),
    Video(SymbolId),
    Sound(SoundId),
}

impl AssetId {
    /// What kind of asset it is, as the command line and the MCP server name it.
    pub fn kind_name(self) -> &'static str {
        match self {
            Self::Image(_) => "image",
            Self::Video(_) => "video",
            Self::Sound(_) => "audio",
        }
    }

    /// Its identity, as text.
    pub fn uuid(self) -> String {
        match self {
            Self::Image(id) => id.as_uuid().to_string(),
            Self::Video(id) => id.as_uuid().to_string(),
            Self::Sound(id) => id.as_uuid().to_string(),
        }
    }
}

/// What the Library says about an asset.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub id: AssetId,
    pub name: String,
    /// Its pictures' size in pixels.
    pub size: (u32, u32),
    /// Frames of the timeline it takes: one picture to a frame for a video, 1 for an image.
    pub frames: u32,
    /// The file a video was read from.
    pub file: Option<String>,
    /// The pictures taken from each second of a video.
    pub rate: Option<FrameRate>,
    /// The room its pictures take in the document (a video's pictures, each once).
    pub bytes: u64,
    /// How long a video's sound runs, in seconds, when it was read with one.
    pub sound_seconds: Option<f64>,
}

/// Why an asset could not be added or placed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MediaRefusal {
    #[error("there is no such image, video or sound in the library")]
    NoSuchAsset,
    #[error("there is no such scene")]
    NoSuchScene,
    #[error("there is no such layer")]
    NoSuchLayer,
    #[error("the layer is locked")]
    Locked,
    #[error(
        "a {0} layer cannot hold a picture or a video; drop it on another layer or below the layers"
    )]
    WrongLayer(&'static str),
    #[error("the video has no pictures")]
    Empty,
    #[error("the clip would run past the last frame there can be")]
    TooLong,
    #[error("the library has no room for another picture ({MAX_BITMAPS} at most)")]
    TooManyPictures,
    #[error("the picture does not fit in the room the document has left for pictures")]
    TooManyBytes,
    #[error("the library has no room for another sound ({MAX_SOUNDS} at most)")]
    TooManySounds,
    #[error("the sound does not fit in the room the document has left for sounds")]
    SoundTooLarge,
    #[error("another sound already starts on that frame of the layer")]
    SoundThere,
    #[error("no sound of the layer plays past its first frame here")]
    NoSoundHere,
    #[error("{0} is still on the timeline; delete its keyframes first")]
    InUse(String),
    #[error("{0}")]
    Build(String),
}

/// Every video, image and sound in the library, in that order, each in the library's order. An
/// image is a bitmap no video shows, so a video's hundreds of pictures are not listed one by
/// one; a sound is one no video owns.
pub fn assets(document: &Document) -> Vec<Asset> {
    let videos: Vec<&Symbol> = document
        .symbols()
        .iter()
        .filter(|s| s.video().is_some())
        .collect();
    let in_videos = video_pictures(&videos);
    let mut out: Vec<Asset> = videos
        .iter()
        .map(|symbol| video_asset(document, symbol))
        .collect();
    out.extend(
        document
            .bitmaps()
            .iter()
            .filter(|b| !in_videos.contains(&b.id()))
            .map(|b| Asset {
                id: AssetId::Image(b.id()),
                name: b.name().to_owned(),
                size: (b.width(), b.height()),
                frames: 1,
                file: None,
                rate: None,
                bytes: b.byte_len(),
                sound_seconds: None,
            }),
    );
    out.extend(audio::sound_assets(document));
    out
}

/// The asset `id` describes, if the library has it.
pub fn asset(document: &Document, id: AssetId) -> Option<Asset> {
    match id {
        AssetId::Video(symbol) => document
            .symbol(symbol)
            .filter(|s| s.video().is_some())
            .map(|s| video_asset(document, s)),
        AssetId::Image(_) => assets(document).into_iter().find(|a| a.id == id),
        AssetId::Sound(sound) => document
            .sound(sound)
            .filter(|_| !document.video_sounds().any(|s| s == sound))
            .map(|s| audio::sound_asset(document, s)),
    }
}

/// The asset called `name`, or whose identity is `name`: what a person or an agent typed.
pub fn find(document: &Document, name: &str) -> Option<Asset> {
    let wanted = name.trim();
    let all = assets(document);
    all.iter()
        .find(|a| a.id.uuid().eq_ignore_ascii_case(wanted))
        .or_else(|| all.iter().find(|a| a.name == wanted))
        .or_else(|| all.iter().find(|a| a.name.eq_ignore_ascii_case(wanted)))
        .cloned()
}

/// The bitmaps the videos show.
fn video_pictures(videos: &[&Symbol]) -> HashSet<BitmapId> {
    videos
        .iter()
        .flat_map(|s| s.timeline().layers())
        .flat_map(|l| l.spans())
        .flat_map(|span| span.elements())
        .filter_map(|c| match c {
            Content::Bitmap(b) => Some(b.bitmap()),
            _ => None,
        })
        .collect()
}

fn video_asset(document: &Document, symbol: &Symbol) -> Asset {
    let pictures = video_pictures(&[symbol]);
    let size = first_picture(document, symbol).map_or((0, 0), |b| (b.width(), b.height()));
    Asset {
        id: AssetId::Video(symbol.id()),
        name: symbol.name().to_owned(),
        size,
        frames: u32::try_from(symbol.timeline().frame_count()).unwrap_or(u32::MAX),
        file: symbol.video().map(|v| v.file().to_owned()),
        rate: symbol.video().map(flare_document::VideoSource::rate),
        bytes: pictures
            .iter()
            .filter_map(|id| document.bitmap(*id))
            .map(Bitmap::byte_len)
            .sum(),
        sound_seconds: symbol
            .video()
            .and_then(flare_document::VideoSource::sound)
            .and_then(|id| document.sound(id))
            .map(flare_document::Sound::seconds),
    }
}

/// The first picture a video shows, which gives its size and its preview.
pub fn first_picture<'a>(document: &'a Document, symbol: &Symbol) -> Option<&'a Bitmap> {
    symbol
        .timeline()
        .layers()
        .iter()
        .flat_map(|l| l.spans())
        .flat_map(|span| span.elements())
        .find_map(|c| match c {
            Content::Bitmap(b) => document.bitmap(b.bitmap()),
            _ => None,
        })
}

/// The commands that add a picture called `name` to the library, and its identity. A picture
/// the library already has is not added again: its identity comes back with no commands. With a
/// `photo_quality` it is kept as a photo (a JPEG) when that is smaller.
pub fn add_image(
    document: &Document,
    name: &str,
    (width, height): (u32, u32),
    rgba: Vec<u8>,
    photo_quality: Option<u8>,
) -> Result<(Vec<Command>, BitmapId), MediaRefusal> {
    let name = match name.trim() {
        "" => "Image",
        trimmed => trimmed,
    };
    let bitmap = Bitmap::new(BitmapId::new(), name, width, height, rgba)
        .map_err(|e| MediaRefusal::Build(e.to_string()))?;
    let bitmap = match photo_quality.map(|q| bitmap.as_photo(q)) {
        None | Some(Err(BitmapError::PhotoNotSmaller)) => bitmap,
        Some(Ok(photo)) => photo,
        Some(Err(e)) => return Err(MediaRefusal::Build(e.to_string())),
    };
    if let Some(same) = document
        .bitmaps()
        .iter()
        .find(|b| b.content_hash() == bitmap.content_hash())
    {
        return Ok((Vec::new(), same.id()));
    }
    if document.bitmaps().len() >= MAX_BITMAPS {
        return Err(MediaRefusal::TooManyPictures);
    }
    let held: u64 = document.bitmaps().iter().map(Bitmap::byte_len).sum();
    if held.saturating_add(bitmap.byte_len()) > MAX_TOTAL_BITMAP_BYTES {
        return Err(MediaRefusal::TooManyBytes);
    }
    let id = bitmap.id();
    Ok((vec![Command::AddBitmap(bitmap)], id))
}

/// Update every placement, including those inside symbols, without rebuilding timelines.
/// A video owns its frame images, so neither side may be a hidden video frame.
pub fn replace_image(
    document: &Document,
    target: AssetId,
    source: AssetId,
) -> Result<Vec<Command>, MediaRefusal> {
    let (AssetId::Image(old), AssetId::Image(new)) = (target, source) else {
        return Err(MediaRefusal::Build(
            "replacement requires two still images".into(),
        ));
    };
    let listed = assets(document);
    if ![target, source]
        .into_iter()
        .all(|id| listed.iter().any(|a| a.id == id))
    {
        return Err(MediaRefusal::NoSuchAsset);
    }
    let dest = document.bitmap(old).ok_or(MediaRefusal::NoSuchAsset)?;
    let src = document.bitmap(new).ok_or(MediaRefusal::NoSuchAsset)?;
    if (dest.width(), dest.height()) != (src.width(), src.height()) {
        return Err(MediaRefusal::Build(
            "replacement must have the same pixel dimensions".into(),
        ));
    }
    if dest.content_hash() == src.content_hash() {
        return Err(MediaRefusal::Build(
            "these images already have identical pixels".into(),
        ));
    }
    Ok(vec![Command::ReplaceBitmap(dest.with_picture(src))])
}

/// The commands that take `id` out of the library: a picture, or a video with the pictures no
/// other symbol shows. Refused while anything on a timeline shows it.
pub fn remove(document: &Document, id: AssetId) -> Result<Vec<Command>, MediaRefusal> {
    let found = asset(document, id).ok_or(MediaRefusal::NoSuchAsset)?;
    if let AssetId::Sound(sound) = id {
        if audio::cued(document, sound) {
            return Err(MediaRefusal::InUse(found.name));
        }
        return Ok(vec![Command::RemoveSound(sound)]);
    }
    let timelines = || {
        document
            .scenes()
            .iter()
            .map(flare_document::Scene::timeline)
            .chain(document.symbols().iter().map(Symbol::timeline))
    };
    let shows = |content: &Content| match (content, id) {
        (Content::Bitmap(b), AssetId::Image(bitmap)) => b.bitmap() == bitmap,
        (Content::Instance(i), AssetId::Video(symbol)) => i.symbol() == symbol,
        _ => false,
    };
    let used = timelines()
        .flat_map(|t| t.layers())
        .flat_map(|l| l.spans())
        .flat_map(|s| s.elements())
        .any(shows);
    if used {
        return Err(MediaRefusal::InUse(found.name));
    }
    match id {
        AssetId::Sound(sound) => Ok(vec![Command::RemoveSound(sound)]),
        AssetId::Image(bitmap) => Ok(vec![Command::RemoveBitmap(bitmap)]),
        AssetId::Video(symbol) => {
            let video = document.symbol(symbol).ok_or(MediaRefusal::NoSuchAsset)?;
            let others: Vec<&Symbol> = document
                .symbols()
                .iter()
                .filter(|s| s.id() != symbol)
                .collect();
            let elsewhere = video_pictures(&others);
            let scenes: HashSet<BitmapId> = document
                .scenes()
                .iter()
                .flat_map(|s| s.timeline().layers())
                .flat_map(|l| l.spans())
                .flat_map(|s| s.elements())
                .filter_map(|c| match c {
                    Content::Bitmap(b) => Some(b.bitmap()),
                    _ => None,
                })
                .collect();
            let mut pictures: Vec<BitmapId> = video_pictures(&[video])
                .into_iter()
                .filter(|b| !elsewhere.contains(b) && !scenes.contains(b))
                .collect();
            pictures.sort_by_key(|b| *b.as_uuid());
            let mut commands = vec![Command::RemoveSymbol(symbol)];
            commands.extend(pictures.into_iter().map(Command::RemoveBitmap));
            // Its sound goes with it, unless a cue or another video plays it too.
            if let Some(sound) = video.video().and_then(flare_document::VideoSource::sound) {
                let cued = timelines().any(|t| t.cues().any(|(_, c)| c.sound == sound));
                let shared = others
                    .iter()
                    .any(|s| s.video().and_then(flare_document::VideoSource::sound) == Some(sound));
                if !cued && !shared {
                    commands.push(Command::RemoveSound(sound));
                }
            }
            Ok(commands)
        }
    }
}

#[cfg(test)]
mod sound_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod trim_tests;
