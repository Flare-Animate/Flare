#![allow(clippy::expect_used)]

//! A video's sound, kept with its pictures or left out with a reason.

use super::super::*;
use super::{fixture, picture, plan_at, small_plan};

/// Half a second of a quiet tone at 8 kHz, as a WAV file.
fn tone() -> Vec<u8> {
    let samples: Vec<i16> = (0..4000).map(|i| ((i % 40) as i16 - 20) * 200).collect();
    flare_audio::wav_pcm16(&samples, 8000, 1).expect("wav")
}

fn bring(
    f: &super::Fixture,
    to: Destination,
    soundtrack: Soundtrack,
) -> Result<Placed, VideoRefusal> {
    let plan = small_plan(f);
    place(
        f.session.document(),
        to,
        "clip",
        "clip.mp4",
        &plan,
        vec![picture(1), picture(2)],
        soundtrack,
    )
}

#[test]
fn the_sound_comes_in_with_the_pictures_and_goes_with_them_on_undo() {
    for library in [false, true] {
        let mut f = fixture();
        let to = if library {
            Destination::Library
        } else {
            Destination::Stage {
                scene: f.scene,
                frame: 0,
            }
        };
        let placed = bring(&f, to, Soundtrack::Read(tone())).expect("placed");
        let SoundOutcome::Kept { sound, seconds } = placed.sound else {
            panic!("kept: {:?}", placed.sound);
        };
        assert!((seconds - 0.5).abs() < 1e-3);
        f.session.apply(placed.commands).expect("applies");
        let document = f.session.document();
        assert_eq!(document.sounds().len(), 1);
        assert_eq!(document.sounds()[0].name(), "clip");
        let mark = document.symbol(placed.symbol).and_then(|s| s.video());
        assert_eq!(
            mark.and_then(flare_document::VideoSource::sound),
            Some(sound)
        );
        if !library {
            let clips = document.clip_sounds(document.scenes()[0].timeline());
            assert_eq!(clips.len(), 1, "the clip plays it");
            assert_eq!((clips[0].1.start, clips[0].1.sound), (0, sound));
        }
        assert!(f.session.undo(), "undo");
        assert!(f.session.document().sounds().is_empty(), "one undo step");
    }
}

#[test]
fn a_silent_video_or_a_sound_left_out_still_brings_the_pictures() {
    let f = fixture();
    let to = Destination::Library;
    let silent = bring(&f, to, Soundtrack::Silent).expect("placed");
    assert_eq!(silent.sound, SoundOutcome::Silent);
    let why = "the pictures play at 2 times the video's speed".to_owned();
    let left = bring(&f, to, Soundtrack::LeftOut(why.clone())).expect("placed");
    assert_eq!(left.sound.left_out(), Some(why.as_str()));
    let damaged = bring(&f, to, Soundtrack::Read(vec![1, 2, 3])).expect("placed");
    let said = damaged.sound.left_out().expect("left out");
    assert!(said.contains("could not be read"), "{said}");
    for placed in [silent, left, damaged] {
        assert!(
            placed
                .commands
                .iter()
                .all(|c| !matches!(c, flare_commands::Command::AddSound(_))),
            "no sound added"
        );
        assert_eq!(placed.frames, 2, "the pictures still come in");
    }
}

#[test]
fn the_sound_is_left_out_when_the_pictures_change_the_videos_speed() {
    let f = fixture(); // 24 frames a second
    let why = sound_refusal(&plan_at(&f, 12)).expect("twice as fast");
    assert!(why.contains("2.00 times"), "{why}");
    assert_eq!(sound_refusal(&plan_at(&f, 24)), None, "its own speed");
}
