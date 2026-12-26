//! How wide a brush stroke is at each of its points: the pen's pressure through the brush's
//! curve, the speed of the hand, and the tapers at its ends. The live preview and the finished
//! outline both take their widths from here, so what is drawn while dragging is what is kept.

use std::f64::consts::FRAC_PI_2;

use flare_input::{InputSample, PressureCurve};
use glamx::DVec2;

use super::{Nib, SPEED_REACH, Texture};

/// The longest taper, in stage units.
pub const MAX_TAPER: f64 = 2000.0;

/// How a stroke thins at its start and its end: over a length of the line, the pressure eases
/// in from none (and out to none) along a quarter sine, which starts and ends a line more softly
/// than a straight ramp. A stroke shorter than the two lengths together tapers over all of
/// itself, both lengths cut in proportion. As it acts on pressure, the tip is as thin as the
/// brush's lightest touch, and a mouse, which presses fully, gets tapered ends too.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taper {
    start: f64,
    end: f64,
}

impl Taper {
    /// No taper at either end.
    pub const NONE: Self = Self {
        start: 0.0,
        end: 0.0,
    };

    /// A taper over `start` stage units at the start and `end` at the end, each kept between 0
    /// and [`MAX_TAPER`] (a value that is not a number is no taper).
    pub fn new(start: f64, end: f64) -> Self {
        let keep = |length: f64| {
            if length.is_finite() {
                length.clamp(0.0, MAX_TAPER)
            } else {
                0.0
            }
        };
        Self {
            start: keep(start),
            end: keep(end),
        }
    }

    pub fn start(&self) -> f64 {
        self.start
    }

    pub fn end(&self) -> f64 {
        self.end
    }

    /// The share of the pen's pressure kept at `along` stage units into a line `total` long,
    /// from 0 at a tapered tip to 1 outside the tapers.
    pub fn factor(&self, along: f64, total: f64) -> f64 {
        let wanted = self.start + self.end;
        if wanted <= 0.0 || !(total.is_finite() && total > 0.0) {
            return 1.0;
        }
        let cut = if wanted > total { total / wanted } else { 1.0 };
        let (start, end) = (self.start * cut, self.end * cut);
        let along = along.clamp(0.0, total);
        let mut factor = 1.0;
        if start > 0.0 && along < start {
            factor *= (along / start * FRAC_PI_2).sin();
        }
        let left = total - along;
        if end > 0.0 && left < end {
            factor *= (left / end * FRAC_PI_2).sin();
        }
        factor
    }
}

/// Everything about the brush that decides a stroke's shape: the width at full pressure, the
/// pressure curve, the nib, how much the width answers speed instead of pressure, the tapers, and
/// the texture.
#[derive(Clone, Debug, PartialEq)]
pub struct BrushStroke {
    pub width: f64,
    pub curve: PressureCurve,
    pub nib: Nib,
    /// From 0 to 1. The samples are one frame apart, so a long step between them is a fast
    /// move; at full `velocity` a fast move thins the line down to the curve's minimum and a slow
    /// one keeps it at its full width, which is how a Grease Pencil or an ink pen seems to behave
    /// without a tablet.
    pub velocity: f32,
    pub taper: Taper,
    /// Strands and grain; solid by default.
    pub texture: Texture,
}

impl BrushStroke {
    /// A round brush `width` wide that follows `curve`, with no speed response or taper.
    pub fn new(width: f64, curve: PressureCurve) -> Self {
        Self {
            width,
            curve,
            nib: Nib::ROUND,
            velocity: 0.0,
            taper: Taper::NONE,
            texture: Texture::SOLID,
        }
    }

    /// The points of `samples` a stroke is made of: a sample where the pen did not move adds
    /// nothing to the line, so only the first at each place is kept.
    pub fn spine(samples: &[InputSample]) -> Vec<InputSample> {
        let mut kept: Vec<InputSample> = Vec::with_capacity(samples.len());
        for s in samples {
            if kept
                .last()
                .is_none_or(|last| (last.x, last.y) != (s.x, s.y))
            {
                kept.push(*s);
            }
        }
        kept
    }

    /// The fraction of the full width at each point of `spine` (as [`BrushStroke::spine`] gives
    /// it), from the curve's minimum to 1.
    pub fn width_factors(&self, spine: &[InputSample]) -> Vec<f64> {
        self.width_samples(spine, false)
            .into_iter()
            .map(|p| p.half)
            .collect()
    }

    /// A sparse input may jump over one or both tapers in a single sample. Insert
    /// at most eight width knots per end, without counting them as slower pen motion.
    /// Here half is relative to the full half-width, before applying brush size.
    pub(super) fn width_samples(&self, spine: &[InputSample], refine: bool) -> Vec<super::Spine> {
        let velocity = if self.velocity.is_finite() {
            f64::from(self.velocity.clamp(0.0, 1.0))
        } else {
            0.0
        };
        let at = |i: usize| DVec2::new(spine[i].x, spine[i].y);
        let total: f64 = (1..spine.len()).map(|i| at(i).distance(at(i - 1))).sum();
        let mut knots = Vec::new();
        let wanted = self.taper.start + self.taper.end;
        if refine && total.is_finite() && wanted > 0.0 {
            let step = (total / wanted).min(1.0) / 8.;
            for k in 1..=8 {
                knots.push(self.taper.start * k as f64 * step);
                knots.push(total - self.taper.end * k as f64 * step);
            }
            knots.sort_by(f64::total_cmp);
        }
        let min = f64::from(self.curve.min());
        let speed = |i: usize| {
            let step = at((i + 1).min(spine.len() - 1)).distance(at(i.saturating_sub(1)));
            1.0 - (1.0 - min) * (step / 2.0 / SPEED_REACH).clamp(0.0, 1.0)
        };
        let sample = |at, pressure: f32, speed: f64, distance| {
            let taper = self.taper.factor(distance, total);
            let ink = f64::from(self.curve.width_factor(pressure * taper as f32));
            let dynamic = min + (speed - min) * taper;
            super::Spine {
                at,
                half: ink + (dynamic - ink) * velocity,
            }
        };
        let mut out = Vec::with_capacity(spine.len() + knots.len());
        let mut knots = knots.into_iter().peekable();
        let mut along = 0.;
        for (i, point) in spine.iter().enumerate() {
            let current = if velocity > 0. { speed(i) } else { 1. };
            if i > 0 {
                let length = at(i).distance(at(i - 1));
                let end = along + length;
                while let Some(k) = knots.next_if(|&k| k < end) {
                    let previous = out.last().map_or(at(i - 1), |p: &super::Spine| p.at);
                    if k <= along || end - k < 0.01 {
                        continue;
                    }
                    let t = (k - along) / length;
                    let pos = at(i - 1).lerp(at(i), t);
                    if previous.distance(pos) < 0.01 {
                        continue;
                    }
                    let start = spine[i - 1].pressure;
                    let pressure = start + (point.pressure - start) * t as f32;
                    let blended = if velocity > 0. {
                        current + (speed(i - 1) - current) * (1. - t)
                    } else {
                        1.
                    };
                    out.push(sample(pos, pressure, blended, k));
                }
                along = end;
            }
            out.push(sample(at(i), point.pressure, current, along));
        }
        out
    }

    /// How far the stroke reaches to each side of each point of `spine`: half the width there,
    /// times how far the nib reaches across the line in the direction it is heading. This is what
    /// a ribbon preview of the stroke draws.
    pub fn half_widths(&self, spine: &[InputSample]) -> Vec<f64> {
        let last = spine.len().saturating_sub(1);
        self.width_factors(spine)
            .into_iter()
            .enumerate()
            .map(|(i, factor)| {
                let (a, b) = (spine[i.saturating_sub(1)], spine[(i + 1).min(last)]);
                let reach = self.nib.reach_across(DVec2::new(b.x - a.x, b.y - a.y));
                self.width / 2.0 * factor * reach
            })
            .collect()
    }
}
