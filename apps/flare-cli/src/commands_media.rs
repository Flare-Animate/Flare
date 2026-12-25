//! The sound, video, bitmap and import commands. They live in their own enum, flattened into
//! `Command`, so `commands.rs` stays under its size limit; the command line is unchanged.

use clap::Subcommand;
use std::path::PathBuf;

use crate::project;

#[derive(Subcommand)]
pub enum MediaCommands {
    /// Add a sound file (WAV, MP3, Ogg Vorbis or FLAC) on a new layer.
    SoundImport(crate::project::SoundImportArgs),
    /// Play a sound longer or shorter at the same pitch: --percent of how long it was recorded.
    SoundStretch(crate::project::SoundStretchArgs),
    /// Bring a video in to draw over: its pictures (at --fps, one a frame from --frame) in a
    /// Graphic symbol on a new bottom layer, its sound in step ("sound" says if it was kept).
    /// Prints what it makes; refuses one too large, saying what would fit. Needs ffmpeg.
    VideoImport(crate::video::VideoImportArgs),
    /// Store the library's bitmaps as photos (JPEG, about a ninth of the room for video frames)
    /// or lossless, as Animate's Bitmap Properties do; every bitmap unless `--bitmap` names some.
    BitmapCompression(crate::bitmaps::BitmapCompressionArgs),
    /// Bring a Flash movie into a project, as File > Import > Import to Stage or Library.
    ImportInto(crate::project::ImportIntoArgs),
    /// Key a mouth Graphic to a voice, as Single Frame keyframes of its drawings.
    LipSync(crate::lipsync::LipSyncArgs),
    /// Read another art tool's pen profiles (`.abr`, `.kpp`, `.bundle`) as Flare's brush presets;
    /// with `--out` also write them as Flare's portable brush-profile file.
    BrushImport(crate::brush::BrushImportArgs),
    /// How loud each sound is on every frame from its cue (`[low, high]` samples), to animate to.
    SoundWaveform {
        path: PathBuf,
        /// Only this sound, by name or id.
        #[arg(long)]
        sound: Option<String>,
    },
}

pub fn run(command: MediaCommands) -> anyhow::Result<serde_json::Value> {
    Ok(match command {
        MediaCommands::SoundImport(args) => {
            project::sound_import(&args.path, &args.sound, args.at)?
        }
        MediaCommands::SoundStretch(args) => project::sound_stretch(&args)?,
        MediaCommands::SoundWaveform { path, sound } => {
            project::sound_waveform(&path, sound.as_deref())?
        }
        MediaCommands::VideoImport(args) => crate::video::run(args)?,
        MediaCommands::BitmapCompression(args) => crate::bitmaps::run(args)?,
        MediaCommands::ImportInto(args) => project::import_into(args)?,
        MediaCommands::LipSync(args) => crate::lipsync::run(args)?,
        MediaCommands::BrushImport(args) => crate::brush::run(args)?,
    })
}
