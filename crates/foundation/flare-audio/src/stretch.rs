//! A sound played longer or shorter with its pitch kept, as an editor's "time stretch" does:
//! short overlapping pieces of the sound are laid down at a new spacing, each piece taken from
//! near where it falls in the sound at the point that lines up best with the piece before
//! (WSOLA: overlap-add with a search for the most similar waveform), so the joins do not beat.

use crate::{Audio, Excerpt, MAX_DECODED_SAMPLES};

/// The length of a piece. Long enough to hold a few cycles of a low voice, short enough that a
/// consonant is not smeared.
const PIECE_SECONDS: f64 = 0.04;
/// How far from its place a piece may be taken to line up with the one before.
const SEEK_SECONDS: f64 = 0.012;
/// Samples skipped between those compared when lining up, and between places tried: the match
/// is as good, at a quarter of the work.
const STEP: usize = 2;
/// The least and the most a sound is stretched by.
pub const STRETCH_RANGE: std::ops::RangeInclusive<f64> = 0.25..=4.0;

impl Audio {
    /// The `excerpt` of this sound played `factor` times as long (2.0 is half speed) at the same
    /// pitch. `None` for a factor outside [`STRETCH_RANGE`], an excerpt with nothing in it, or a
    /// result longer than a decoded sound may be.
    pub fn stretched(&self, excerpt: Excerpt, factor: f64) -> Option<Audio> {
        if !(factor.is_finite() && STRETCH_RANGE.contains(&factor)) {
            return None;
        }
        let range = excerpt.frames(self.sample_rate(), self.frames());
        if range.is_empty() {
            return None;
        }
        let channels = usize::from(self.channels());
        let input = &self.samples[range.start * channels..range.end * channels];
        let length = range.len();
        let out_frames = ((length as f64) * factor).round() as usize;
        if out_frames == 0 || out_frames.checked_mul(channels)? > MAX_DECODED_SAMPLES {
            return None;
        }
        if (factor - 1.0).abs() < 1e-9 {
            return Audio::new(self.sample_rate(), self.channels(), input.to_vec());
        }
        let rate = f64::from(self.sample_rate());
        let piece = (((rate * PIECE_SECONDS) as usize).max(16) / 2) * 2;
        let hop_out = piece / 2;
        let hop_in = hop_out as f64 / factor;
        let seek = (rate * SEEK_SECONDS) as usize;
        let window: Vec<f32> = (0..piece)
            .map(|i| {
                let phase = std::f32::consts::TAU * i as f32 / piece as f32;
                0.5 - 0.5 * phase.cos()
            })
            .collect();
        // The channels added together, for lining pieces up; silence past the end.
        let mono = |frame: usize| -> f32 {
            if frame >= length {
                return 0.0;
            }
            input[frame * channels..(frame + 1) * channels].iter().sum()
        };
        let mut out = vec![0.0_f32; (out_frames + piece) * channels];
        let mut weight = vec![0.0_f32; out_frames + piece];
        let mut previous: Option<usize> = None;
        let mut index = 0_usize;
        loop {
            let out_at = index * hop_out;
            if out_at >= out_frames {
                break;
            }
            let nominal = ((index as f64) * hop_in).round() as usize;
            let start = match previous {
                None => nominal,
                Some(before) => {
                    // What would follow the last piece in the sound, and the place near where
                    // this piece belongs whose waveform is most like it.
                    let natural = before + hop_out;
                    let mut best = (nominal, f32::MIN);
                    for candidate in (nominal.saturating_sub(seek)..=nominal + seek).step_by(STEP) {
                        let score: f32 = (0..hop_out)
                            .step_by(STEP)
                            .map(|i| mono(natural + i) * mono(candidate + i))
                            .sum();
                        if score > best.1 {
                            best = (candidate, score);
                        }
                    }
                    best.0
                }
            };
            for (i, w) in window.iter().enumerate() {
                let from = start + i;
                if from >= length {
                    break;
                }
                let to = out_at + i;
                for c in 0..channels {
                    out[to * channels + c] += input[from * channels + c] * w;
                }
                weight[to] += w;
            }
            previous = Some(start);
            index += 1;
        }
        for (frame, w) in weight.iter().take(out_frames).enumerate() {
            if *w > 1e-3 {
                for c in 0..channels {
                    out[frame * channels + c] /= w;
                }
            }
        }
        out.truncate(out_frames * channels);
        Audio::new(self.sample_rate(), self.channels(), out)
    }
}
