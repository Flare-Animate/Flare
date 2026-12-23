#![allow(clippy::expect_used)]

use crate::{Audio, Excerpt};

const RATE: u32 = 8000;

/// `seconds` of a sine at `hz`, in `channels`.
fn tone(hz: f32, seconds: f32, channels: u16) -> Audio {
    let frames = (seconds * RATE as f32) as usize;
    let samples = (0..frames)
        .flat_map(|i| {
            let v = 0.5 * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
            std::iter::repeat_n(v, usize::from(channels))
        })
        .collect();
    Audio::new(RATE, channels, samples).expect("audio")
}

/// How many times a second the first channel crosses zero going up: the pitch of a tone.
fn pitch(audio: &Audio) -> f32 {
    let channels = usize::from(audio.channels());
    let first: Vec<f32> = audio.samples().iter().step_by(channels).copied().collect();
    let ups = first
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count();
    ups as f32 / audio.seconds() as f32
}

#[test]
fn a_stretched_tone_lasts_longer_or_shorter_at_the_same_pitch() {
    let source = tone(220.0, 1.0, 2);
    for factor in [0.5, 1.5, 2.0] {
        let out = source.stretched(Excerpt::WHOLE, factor).expect("stretched");
        assert_eq!(out.channels(), 2);
        assert!(
            (out.seconds() - factor).abs() < 0.01,
            "{factor}: {} s",
            out.seconds()
        );
        let heard = pitch(&out);
        assert!((heard - 220.0).abs() < 12.0, "{factor}: {heard} Hz");
        let loudest = out.samples().iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(loudest > 0.4 && loudest < 0.6, "{factor}: level {loudest}");
    }
}

#[test]
fn only_the_excerpt_is_stretched_and_bad_factors_or_empty_parts_give_nothing() {
    let source = tone(220.0, 1.0, 1);
    let part = source
        .stretched(Excerpt::slice(0.25, 0.5), 2.0)
        .expect("part");
    assert!((part.seconds() - 1.0).abs() < 0.01);
    let same = source.stretched(Excerpt::WHOLE, 1.0).expect("same");
    assert_eq!(same, source);
    assert!(source.stretched(Excerpt::WHOLE, 0.1).is_none());
    assert!(source.stretched(Excerpt::WHOLE, f64::NAN).is_none());
    assert!(source.stretched(Excerpt::from(5.0), 2.0).is_none());
}
