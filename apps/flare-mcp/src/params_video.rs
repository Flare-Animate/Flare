//! Parameters of the tools that bring a video in to draw over.

use schemars::JsonSchema;
use serde::Deserialize;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlanVideoImport {
    /// The movie's file name inside the configured export directory (MP4, MOV, AVI, MKV, WebM,
    /// MPEG or FLV).
    pub source: String,
    /// Pictures to take from each second of the video, each one frame of the timeline; the
    /// document's rate by default, which keeps the video's timing.
    pub fps: Option<f64>,
    /// The most of the video to read, from its start, in minutes (up to 60); as much of the first
    /// minute as fits by default.
    pub max_minutes: Option<f64>,
    /// The pictures' longest side in pixels, 16 to 3840 (960 by default); never enlarged.
    pub max_side: Option<u32>,
    /// The JPEG quality the pictures are kept at, 1 to 100 (92 by default).
    pub quality: Option<u8>,
    /// Keep the pictures exactly, not as JPEGs (about nine times the room in the file).
    pub lossless: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ImportVideo {
    /// The movie's file name inside the configured export directory.
    pub source: String,
    /// As in plan_video_import.
    pub fps: Option<f64>,
    pub max_minutes: Option<f64>,
    pub max_side: Option<u32>,
    pub quality: Option<u8>,
    pub lossless: Option<bool>,
    /// How opaque the stage draws the layer while editing, 0 to 100 (100 by default; lower it to trace over the video).
    pub opacity: Option<u8>,
    /// The frame the video starts on; defaults to 0.
    pub frame: Option<u32>,
    /// The layer's and the symbol's name; the file's name by default.
    pub name: Option<String>,
    /// Into the Library only, to be placed with place_media, instead of on a new layer.
    pub to_library: Option<bool>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetBitmapCompression {
    /// "photo" (a JPEG: about a ninth of the room for a frame of video, which looks the same) or
    /// "lossless" (every pixel exactly).
    pub compression: String,
    /// For photo: the JPEG quality, 1 to 100 (92 by default).
    pub quality: Option<u8>,
    /// The bitmaps to change, by id; every bitmap in the library when left out.
    pub bitmaps: Option<Vec<String>>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ImportMedia {
    /// The picture's or video's file name inside the configured export directory: PNG, JPEG,
    /// GIF, BMP, TIFF, WebP and the other still formats, or MP4, MOV, AVI, MKV, WebM, MPEG, FLV.
    pub source: String,
    /// The name it has in the Library; the file's by default.
    pub name: Option<String>,
    /// Also put it on the timeline from this frame, in the same undo step, as File > Import >
    /// Import Image does; left out, it only goes into the Library.
    pub frame: Option<u32>,
    /// With `frame`, the layer to put it on (as place_media does); a new layer at the bottom of
    /// the first scene when left out.
    pub layer: Option<String>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlaceMedia {
    /// The picture's or video's name or id in the Library (from list_media).
    pub asset: String,
    /// The frame the clip starts on; defaults to 0.
    pub frame: Option<u32>,
    /// The layer to put it on, where it replaces the frames it covers; a new layer at the bottom
    /// of the first scene when left out.
    pub layer: Option<String>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TrimClip {
    /// The layer the clip is on.
    pub layer: String,
    /// The frame the clip starts on now.
    pub start: u32,
    /// The frame it should start on; its end stays where it is.
    pub to: Option<u32>,
    /// The frame after its last, once trimmed.
    pub end: Option<u32>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveMedia {
    /// The picture's or video's name or id in the Library.
    pub asset: String,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveClip {
    /// The layer it is on now.
    pub layer: String,
    /// The frame it starts on now: a keyframe's (a clip's or a drawing's), or else a sound's.
    pub start: u32,
    /// The frame it should start on.
    pub to: u32,
    /// The layer it goes onto; its own when left out. Ignored with `new_layer`.
    pub onto: Option<String>,
    /// Put it on a new layer at the bottom of the first scene instead.
    pub new_layer: Option<bool>,
    /// Fail unless the project is at this revision (from get_info).
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReplaceImage {
    /// Image in the library to update (name or id).
    pub asset: String,
    /// A same-size replacement in the library (name or id).
    pub source: String,
    pub expected_revision: Option<u64>,
}
