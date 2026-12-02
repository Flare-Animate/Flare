//! A video's sound while editing: its clip plays it in step with the pictures, from wherever the
//! playhead is in the clip, as a scrub plays the stretch under the playhead, and not at all on a
//! hidden layer.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{BitmapId, FrameRate, InstanceId, LayerId, SoundId, SymbolId, Transform2D};
use flare_document::{
    Bitmap, BitmapInstance, Content, FrameSpan, Layer, Sound, Symbol, Timeline, VideoSource,
};
use flare_editor::media::{AssetId, Track};

use super::*;

/// What the sound card was asked for, with the stretch of each sound played.
fn heard(ws: &mut Workspace) -> Vec<String> {
    ws.take_audio_events()
        .into_iter()
        .map(|e| match e {
            AudioEvent::Stop => "stop".to_owned(),
            AudioEvent::Play {
                delay_seconds,
                excerpt,
                ..
            } => format!(
                "play@{delay_seconds:.3} from {:.3} for {:.3}",
                excerpt.offset_seconds,
                excerpt.length_seconds.unwrap_or(f64::INFINITY)
            ),
        })
        .collect()
}

/// A 24-frame scene and a one-second video with its sound, placed as a clip from frame 4 on a
/// new layer; settled, paused, at frame 0. The clip's layer comes back too.
fn with_clip(dir: &std::path::Path) -> (egui::Context, Workspace, LayerId) {
    let (ctx, mut ws) = (egui::Context::default(), workspace());
    rect(&mut ws);
    let wav = std::fs::read(wav_file(dir, "walk.wav")).expect("wav");
    let decoded = flare_audio::decode(&wav).expect("decodes");
    let sound = Sound::new(
        SoundId::new(),
        "walk",
        wav,
        decoded.sample_rate(),
        decoded.channels(),
        decoded.frames() as u64,
    )
    .expect("sound");
    let picture = Bitmap::new(BitmapId::new(), "walk 0001", 4, 4, vec![90; 64]).expect("picture");
    let shown = BitmapInstance::new(InstanceId::new(), picture.id(), Transform2D::IDENTITY);
    let span = FrameSpan::new(0, NonZeroU32::new(24).expect("24"), Content::Bitmap(shown));
    let layer = Layer::new(LayerId::new(), "walk", vec![span]).expect("layer");
    let mark = VideoSource::new("walk.mp4", FrameRate::new(24, 1).expect("rate"))
        .expect("mark")
        .with_sound(Some(sound.id()));
    let video =
        Symbol::new(SymbolId::new(), "walk", Timeline::new(vec![layer])).with_video(Some(mark));
    let id = video.id();
    ws.session
        .apply(vec![
            Command::AddBitmap(picture),
            Command::AddSound(sound),
            Command::AddSymbol(video),
        ])
        .expect("applies");
    ws.place_media(AssetId::Video(id), Track::NewLayer, 4);
    let layer = ws.document().scenes()[0]
        .timeline()
        .layers()
        .iter()
        .find(|l| l.name() == "walk")
        .map(Layer::id)
        .expect("the clip's layer");
    ws.set_frame(0);
    run(&mut ws, &ctx, 0.0);
    ws.take_audio_events();
    (ctx, ws, layer)
}

#[test]
fn playing_starts_a_clips_sound_with_its_pictures_even_from_inside_it() {
    let dir = tempfile::tempdir().expect("dir");
    let (ctx, mut ws, _) = with_clip(dir.path());
    ws.playing = true;
    run(&mut ws, &ctx, 0.0);
    assert_eq!(
        heard(&mut ws),
        vec!["stop", "play@0.167 from 0.000 for 1.000"],
        "four frames ahead, for the clip's 24 frames"
    );
    ws.playing = false;
    run(&mut ws, &ctx, 0.0);
    ws.take_audio_events();
    // Started half a second into the clip: no wait, and half a second into its sound.
    ws.set_frame(16);
    ws.take_audio_events();
    ws.playing = true;
    run(&mut ws, &ctx, 0.0);
    assert_eq!(
        heard(&mut ws),
        vec!["stop", "play@0.000 from 0.500 for 0.500"]
    );
}

#[test]
fn scrubbing_a_clip_plays_its_sound_under_the_playhead_and_a_hidden_one_is_silent() {
    let dir = tempfile::tempdir().expect("dir");
    let (ctx, mut ws, layer) = with_clip(dir.path());
    ws.set_frame_in_view(10, 40);
    run(&mut ws, &ctx, 0.1);
    assert_eq!(
        heard(&mut ws),
        vec!["stop", "play@0.000 from 0.250 for 0.050"],
        "six frames into the clip"
    );
    ws.toggle_layer_visible(layer);
    ws.set_frame(0);
    run(&mut ws, &ctx, 0.2);
    ws.take_audio_events();
    ws.playing = true;
    run(&mut ws, &ctx, 0.3);
    assert_eq!(heard(&mut ws), vec!["stop"], "a hidden clip plays nothing");
}
