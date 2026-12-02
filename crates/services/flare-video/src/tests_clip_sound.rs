//! A video clip's sound in an exported movie: where the clip is, from as far into the video as
//! the clip starts.

use flare_core::{InstanceId, SymbolId, Transform2D};
use flare_document::{Instance, PlayMode, Playback, Symbol, VideoSource};

use super::*;

/// One second at 8 kHz: half a second of silence, then half a second of tone.
fn half_silent() -> Sound {
    let tone = tone_wav(8000);
    // The tone's samples start after a 44-byte header; zero the first half of them.
    let mut wav = tone;
    for byte in &mut wav[44..44 + 8000] {
        *byte = 0;
    }
    Sound::new(SoundId::new(), "walk", wav, 8000, 1, 8000).expect("sound")
}

/// A three second film at 24 frames a second with the video's clip on frames 24 to 35, starting
/// `first_frame` pictures into the video.
fn film(first_frame: u32) -> Document {
    let sound = half_silent();
    let rate = FrameRate::new(24, 1).expect("rate");
    let video = Symbol::new(SymbolId::new(), "walk", Timeline::default()).with_video(Some(
        VideoSource::new("walk.mp4", rate)
            .expect("mark")
            .with_sound(Some(sound.id())),
    ));
    let clip = Instance::new(InstanceId::new(), video.id(), Transform2D::IDENTITY).with_playback(
        Playback {
            mode: PlayMode::PlayOnce,
            first_frame,
        },
    );
    let span = FrameSpan::new(
        24,
        NonZeroU32::new(12).expect("twelve"),
        Content::Instance(clip),
    );
    let layer = Layer::new(LayerId::new(), "walk", vec![span]).expect("layer");
    let scene = Scene::new(SceneId::new(), "S", Timeline::new(vec![layer]));
    Document::new(DocumentId::new(), rate, vec![scene], vec![video])
        .expect("document")
        .with_stage(Stage::new(64, 48, Rgba8::WHITE).expect("stage"))
        .with_sounds(vec![sound])
        .expect("sounds")
}

/// The loudest sample of the left channel between two times, in seconds.
fn loudest(doc: &Document, from: f64, to: f64) -> u16 {
    let mut track = audio::Track::new(doc, (24, 1), 3.0)
        .expect("track")
        .expect("a clip's sound is a track");
    let mut left = Vec::new();
    while track.next_start().is_some() {
        left.extend(track.next_pcm().into_iter().step_by(2));
    }
    left[(from * 48_000.0) as usize..(to * 48_000.0) as usize]
        .iter()
        .map(|s| s.unsigned_abs())
        .max()
        .unwrap_or(0)
}

#[test]
fn a_clip_plays_the_stretch_of_its_videos_sound_it_shows() {
    // Starting half a second into the video, the clip shows (and plays) the tone.
    let trimmed = film(12);
    assert!(loudest(&trimmed, 1.05, 1.45) > 3000, "the tone");
    assert!(loudest(&trimmed, 0.0, 0.95) < 300, "silent before the clip");
    assert!(loudest(&trimmed, 1.55, 3.0) < 300, "and after it");
    // From the video's start it shows the silent half, so the film is silent.
    let whole = film(0);
    assert!(loudest(&whole, 0.0, 3.0) < 300, "the silent half");
}
