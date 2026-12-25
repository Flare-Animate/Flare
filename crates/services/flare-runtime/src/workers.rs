//! The worker threads: one loop per kind of job, each waking the front end when it finishes.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use crate::jobs::{AudioJob, Done, IoJob, RenderJob, TextJob};
use crate::pixels::{PixelJob, Pixels};
use crate::run::{run_audio, run_io, run_render_with};
use crate::text::{ExtraFonts, run_text};
use crate::video_import::{VideoJob, run_video};
use flare_render::OnionCache;

/// Called after each result is queued, so the front end can wake up to show it.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Drawing keeps only the newest request: while a frame is being drawn, any number of newer ones
/// (the user is zooming or scrubbing) collapse into the last.
pub(crate) fn render_loop(jobs: &Receiver<RenderJob>, done: &Sender<Done>, wake: &Wake) {
    // The ghosts drawn for one frame are taken again for the next, when the playhead steps.
    let mut ghosts = OnionCache::default();
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        if done.send(run_render_with(&job, &mut ghosts)).is_err() {
            return;
        }
        wake();
    }
}

pub(crate) fn audio_loop(jobs: &Receiver<AudioJob>, done: &Sender<Done>, wake: &Wake) {
    while let Ok(job) = jobs.recv() {
        if done.send(run_audio(job)).is_err() {
            return;
        }
        wake();
    }
}

/// As with drawing, only the newest request matters.
pub(crate) fn text_loop(
    jobs: &Receiver<TextJob>,
    done: &Sender<Done>,
    wake: &Wake,
    fonts: &ExtraFonts,
) {
    while let Ok(first) = jobs.recv() {
        // Only the newest text matters, but a list of families is a different question and is
        // answered however many texts came after it, and fonts that arrived are all added, in
        // order and before the text that may be waiting for them.
        let (mut fonts_in, mut set, mut find, mut preview, mut families) =
            (Vec::new(), None, None, None, false);
        let mut take = |job: TextJob| match job {
            TextJob::Families => families = true,
            job @ TextJob::Set { .. } => set = Some(job),
            job @ TextJob::FindReplace { .. } => find = Some(job),
            job @ TextJob::Preview { .. } => preview = Some(job),
            job @ TextJob::AddFonts { .. } => fonts_in.push(job),
        };
        take(first);
        while let Ok(newer) = jobs.try_recv() {
            take(newer);
        }
        let answers = fonts_in
            .into_iter()
            .chain(families.then_some(TextJob::Families))
            .chain(set)
            .chain(find)
            .chain(preview);
        for job in answers {
            for answer in run_text(job, fonts) {
                if done.send(answer).is_err() {
                    return;
                }
            }
        }
        wake();
    }
}

/// Saves, opens and autosaves, in the order they were asked for.
pub(crate) fn io_loop(jobs: &Receiver<IoJob>, done: &Sender<Done>, wake: &Wake) {
    while let Ok(job) = jobs.recv() {
        if done.send(run_io(job)).is_err() {
            return;
        }
        wake();
    }
}

/// Videos to bring in, one after another.
pub(crate) fn video_loop(
    jobs: &Receiver<(VideoJob, Option<flare_ffmpeg::Tools>)>,
    done: &Sender<Done>,
    wake: &Wake,
) {
    while let Ok((job, tools)) = jobs.recv() {
        if done.send(run_video(job, tools.as_ref())).is_err() {
            return;
        }
        wake();
    }
}

/// Pixel work, in the order it was asked for: a wand click builds on the one before it, and each
/// step of a stroke on the steps before it.
pub(crate) fn pixels_loop(jobs: &Receiver<PixelJob>, done: &Sender<Done>, wake: &Wake) {
    let mut pixels = Pixels::default();
    while let Ok(job) = jobs.recv() {
        let results = pixels.run(job);
        if results.is_empty() {
            continue;
        }
        for result in results {
            if done.send(result).is_err() {
                return;
            }
        }
        wake();
    }
}
