//! Work that must not run on the UI thread: drawing frames, decoding sound, shaping text, and
//! reading and writing files.
//!
//! A front end hands a job an immutable snapshot of the document (cheap to take, see
//! `EditorSession::snapshot`) and gets a result back later through [`Runtime::poll`]. It never
//! waits for a job. Four workers do the work, so a slow save cannot hold up a redraw:
//!
//! - the **render worker** keeps only the newest request;
//! - the **I/O worker** runs saves, opens and autosaves in the order they were asked for;
//! - the **audio** and **text** workers decode and shape (the audio worker also reads a voice
//!   for lip sync, running Rhubarb Lip Sync when asked), each on a thread of its own because
//!   the first use of either takes a while;
//! - the **video** worker reads a movie brought in to draw over, a picture at a time;
//! - the **pixels** worker does the Magic Wand's work on bitmaps, and lays Blur and Smudge
//!   strokes, in order.
//!
//! In [`Mode::Inline`] a job runs on the calling thread and its result is queued exactly as a
//! worker's would be, so everything above this crate follows one code path and headless tests
//! stay deterministic.
#![forbid(unsafe_code)]

mod blend;
mod document_file;
mod export;
mod export_game;
mod freeze;
mod jobs;
mod launch;
mod layer_convert;
mod lipsync;
mod movie;
mod picture;
mod pixels;
mod run;
mod sound;
mod sprites;
mod text;
mod to_bitmap;
mod video_import;
mod waveform;
mod workers;

pub use blend::BlendJob;
pub use document_file::{
    ExportSummary, FileFormat, LoadError, Loaded, MAX_NAMED_FILES, SaveError, Saved, load,
    resolve_save_path, save, saves_in_place, summarize, xfl_folder,
};
pub use export::{
    export_png, export_still, png_bytes, psd_export, rgba_png, still_bytes, svg_export,
};
pub use export_game::{GAME_FORMAT, GAME_FORMAT_VERSION, GameExport, export_game};
pub use flare_audio::MAX_INPUT_BYTES as MAX_AUDIO_INPUT_BYTES;
pub use flare_audio::{Audio, AudioEvent, Decoded, Excerpt, Peaks};
pub use flare_import::VIDEO_EXTENSIONS;
pub use flare_render::{Backdrop, StillFormat, no_transparency};
pub use freeze::{MAX_FREEZE_SCALE, freeze_effects, unfreeze_effects};
pub use jobs::{
    AudioJob, Done, IoJob, RenderJob, Rendered, StretchKey, TextJob, TextPreviewRender,
};
pub use launch::{MAX_OPEN_FILES, find_desktop, find_desktop_with, open_desktop};
pub use layer_convert::{LayerConvertError, convert_layer};
pub use lipsync::{
    Analysis, LipSyncFailure, LipSyncMade, LipSyncRequest, RHUBARB_ENV, RHUBARB_TIME_LIMIT,
    lip_sync, locate_rhubarb, pick_sound,
};
pub use movie::{
    MAX_MOVIE_FRAMES, MAX_MOVIE_SIDE, animated_webp_bytes, apng_bytes, gif_bytes, gif_bytes_on,
};
pub use picture::{STILL_ENDINGS, is_still_ending, picture_bytes};
pub use pixels::{PixelJob, WAND_PREVIEW_SIDE, WandPicked};
use run::run_render_with;
pub use run::{run_audio, run_io, run_render};
pub use sound::{SoundImportError, SoundLayer, decode_sound, sound_layer};
pub use sprites::{MAX_SHEET_FRAMES, MAX_SHEET_SIDE, SpriteSheet, sprite_sheet};
pub use text::{
    ExtraFonts, add_google_fonts, font_families, google_font_families, run_text, text_shape,
};
pub use to_bitmap::convert_to_bitmap;
pub use video_import::{VideoJob, VideoOutcome, VideoProgress, run_video};
pub use waveform::{WaveformError, frame_peaks, sound_waveforms};
pub use workers::Wake;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Jobs run on the calling thread. Used by tests, and until a window exists.
    Inline,
    /// Jobs run on worker threads.
    Threads,
}

pub struct Runtime {
    mode: Mode,
    next_id: u64,
    done_tx: Sender<Done>,
    done_rx: Receiver<Done>,
    workers: Option<Workers>,
    /// Saves, opens and autosaves handed over and not yet reported back.
    io_in_flight: usize,
    fonts: ExtraFonts,
    /// The pixel work run on this thread: inline, or when the worker has gone.
    pixels: pixels::Pixels,
    /// The ffmpeg and ffprobe videos are read with, when not those on PATH.
    video_tools: Option<flare_ffmpeg::Tools>,
    /// The ghosts of onion skin drawn on this thread, when frames are drawn inline.
    ghosts: flare_render::OnionCache,
}

struct Workers {
    render_tx: Option<Sender<RenderJob>>,
    io_tx: Option<Sender<IoJob>>,
    text_tx: Option<Sender<TextJob>>,
    audio_tx: Option<Sender<AudioJob>>,
    pixels_tx: Option<Sender<PixelJob>>,
    video_tx: Option<Sender<(VideoJob, Option<flare_ffmpeg::Tools>)>>,
    handles: Vec<JoinHandle<()>>,
}

impl Runtime {
    pub fn inline() -> Self {
        let (done_tx, done_rx) = channel();
        Self {
            mode: Mode::Inline,
            next_id: 1,
            done_tx,
            done_rx,
            workers: None,
            io_in_flight: 0,
            fonts: Arc::default(),
            pixels: pixels::Pixels::default(),
            video_tools: None,
            ghosts: flare_render::OnionCache::default(),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Makes `font` (the bytes of a font file) known by name to text jobs, before the first one
    /// runs. Tests use this so they do not depend on the fonts a machine has installed.
    pub fn add_font(&mut self, font: Vec<u8>) {
        Arc::make_mut(&mut self.fonts).push(font);
    }

    /// Reads videos with these programs rather than the ffmpeg and ffprobe on PATH. Tests use
    /// this so they do not depend on what a machine has installed.
    pub fn use_video_tools(&mut self, tools: flare_ffmpeg::Tools) {
        self.video_tools = Some(tools);
    }

    /// Starts the worker threads. `wake` is called whenever a result is ready, so the front end
    /// can wake up to show it. Calling this again does nothing.
    pub fn start_threads(&mut self, wake: Wake) {
        if self.workers.is_some() {
            return;
        }
        let (render_tx, render_rx) = channel::<RenderJob>();
        let (io_tx, io_rx) = channel::<IoJob>();
        let (text_tx, text_rx) = channel::<TextJob>();
        let (audio_tx, audio_rx) = channel::<AudioJob>();
        let (pixels_tx, pixels_rx) = channel::<PixelJob>();
        let (video_tx, video_rx) = channel::<(VideoJob, Option<flare_ffmpeg::Tools>)>();
        let spawn = |name: &str, body: Box<dyn FnOnce() + Send>| {
            std::thread::Builder::new().name(name.into()).spawn(body)
        };
        let render = {
            let (done, wake) = (self.done_tx.clone(), Arc::clone(&wake));
            spawn(
                "flare-render",
                Box::new(move || workers::render_loop(&render_rx, &done, &wake)),
            )
        };
        let io = {
            let (done, wake) = (self.done_tx.clone(), Arc::clone(&wake));
            spawn(
                "flare-io",
                Box::new(move || workers::io_loop(&io_rx, &done, &wake)),
            )
        };
        let audio = {
            let (done, wake) = (self.done_tx.clone(), Arc::clone(&wake));
            spawn(
                "flare-audio",
                Box::new(move || workers::audio_loop(&audio_rx, &done, &wake)),
            )
        };
        let pixels = {
            let (done, wake) = (self.done_tx.clone(), Arc::clone(&wake));
            spawn(
                "flare-pixels",
                Box::new(move || workers::pixels_loop(&pixels_rx, &done, &wake)),
            )
        };
        let video = {
            let (done, wake) = (self.done_tx.clone(), Arc::clone(&wake));
            spawn(
                "flare-video-in",
                Box::new(move || workers::video_loop(&video_rx, &done, &wake)),
            )
        };
        let text = {
            let (done, fonts) = (self.done_tx.clone(), Arc::clone(&self.fonts));
            spawn(
                "flare-text",
                Box::new(move || workers::text_loop(&text_rx, &done, &wake, &fonts)),
            )
        };
        // If a thread cannot be started, stay inline rather than lose the work.
        let (Ok(render), Ok(io), Ok(text), Ok(audio), Ok(pixels), Ok(video)) =
            (render, io, text, audio, pixels, video)
        else {
            return;
        };
        self.workers = Some(Workers {
            render_tx: Some(render_tx),
            io_tx: Some(io_tx),
            text_tx: Some(text_tx),
            audio_tx: Some(audio_tx),
            pixels_tx: Some(pixels_tx),
            video_tx: Some(video_tx),
            handles: vec![render, io, text, audio, pixels, video],
        });
        self.mode = Mode::Threads;
    }

    /// A fresh job number. Numbers are never reused, so a late result is never mistaken for a
    /// newer one's.
    pub fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn submit_render(&mut self, job: RenderJob) {
        match self.workers.as_ref().and_then(|w| w.render_tx.as_ref()) {
            Some(tx) => {
                // A send fails only if the worker is gone; draw here instead.
                if let Err(failed) = tx.send(job) {
                    let done = run_render_with(&failed.0, &mut self.ghosts);
                    let _ = self.done_tx.send(done);
                }
            }
            None => {
                let done = run_render_with(&job, &mut self.ghosts);
                let _ = self.done_tx.send(done);
            }
        }
    }

    pub fn submit_audio(&self, job: AudioJob) {
        match self.workers.as_ref().and_then(|w| w.audio_tx.as_ref()) {
            Some(tx) => {
                if let Err(failed) = tx.send(job) {
                    let _ = self.done_tx.send(run_audio(failed.0));
                }
            }
            None => {
                let _ = self.done_tx.send(run_audio(job));
            }
        }
    }

    pub fn submit_text(&self, job: TextJob) {
        match self.workers.as_ref().and_then(|w| w.text_tx.as_ref()) {
            Some(tx) => {
                if let Err(failed) = tx.send(job) {
                    for done in run_text(failed.0, &self.fonts) {
                        let _ = self.done_tx.send(done);
                    }
                }
            }
            None => {
                for done in run_text(job, &self.fonts) {
                    let _ = self.done_tx.send(done);
                }
            }
        }
    }

    pub fn submit_video(&self, job: VideoJob) {
        let tools = self.video_tools.clone();
        match self.workers.as_ref().and_then(|w| w.video_tx.as_ref()) {
            Some(tx) => {
                if let Err(failed) = tx.send((job, tools)) {
                    let (job, tools) = failed.0;
                    let _ = self.done_tx.send(run_video(job, tools.as_ref()));
                }
            }
            None => {
                let _ = self.done_tx.send(run_video(job, tools.as_ref()));
            }
        }
    }

    pub fn submit_pixels(&mut self, job: PixelJob) {
        let job = match self.workers.as_ref().and_then(|w| w.pixels_tx.as_ref()) {
            Some(tx) => match tx.send(job) {
                Ok(()) => return,
                Err(failed) => failed.0,
            },
            None => job,
        };
        for done in self.pixels.run(job) {
            let _ = self.done_tx.send(done);
        }
    }

    pub fn submit_io(&mut self, job: IoJob) {
        self.io_in_flight += 1;
        match self.workers.as_ref().and_then(|w| w.io_tx.as_ref()) {
            Some(tx) => {
                if let Err(failed) = tx.send(job) {
                    let _ = self.done_tx.send(run_io(failed.0));
                }
            }
            None => {
                let _ = self.done_tx.send(run_io(job));
            }
        }
    }

    /// Results that have arrived, oldest first. Never blocks.
    pub fn poll(&mut self) -> Vec<Done> {
        let done: Vec<Done> = self.done_rx.try_iter().collect();
        for finished in &done {
            if finished.is_io() {
                self.io_in_flight = self.io_in_flight.saturating_sub(1);
            }
        }
        done
    }

    /// Whether a save, open or autosave has not been reported back yet.
    pub fn io_pending(&self) -> bool {
        self.io_in_flight > 0
    }

    /// Blocks until every I/O job handed over so far has finished, returning their results.
    /// For shutting down only: a front end otherwise never waits.
    pub fn finish_io(&mut self) -> Vec<Done> {
        let mut all = Vec::new();
        while self.io_in_flight > 0 {
            match self.done_rx.recv() {
                Ok(done) => {
                    if done.is_io() {
                        self.io_in_flight -= 1;
                    }
                    all.push(done);
                }
                Err(_) => break,
            }
        }
        all
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // Closing the channels lets each worker finish its current job and exit; waiting for
        // them means a save in progress is not cut off when the app closes.
        if let Some(mut workers) = self.workers.take() {
            workers.render_tx = None;
            workers.io_tx = None;
            workers.text_tx = None;
            workers.audio_tx = None;
            workers.pixels_tx = None;
            workers.video_tx = None;
            for handle in workers.handles.drain(..) {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod pixels_tests;
#[cfg(test)]
mod psd_tests;
#[cfg(test)]
mod svg_tests;
#[cfg(test)]
mod tests;
