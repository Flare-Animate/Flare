//! The ways a stroke stabilizer steadies a hand, as drawing programs and their helpers (Lazy
//! Nezumi among them) offer them:
//!
//! - **Average**: the moving average of [`Stabilizer`]. The line trails the pen and, when the pen
//!   lifts, runs on to where it was let go. A pen held still holds the line still.
//! - **Catch up**: the same average, but a pen that slows down or stops is caught up with over
//!   time ([`Steady::tick`]), so corners stay sharp and the line never waits on the next move.
//! - **String**: the line is pulled behind the pen on a string of fixed length. It moves only
//!   when the string is taut, so wobbles shorter than the string never reach the line, and it
//!   stops where the string's end is when the pen lifts.

use crate::{InputSample, Stabilizer};

/// The longest string, in screen pixels.
pub const MAX_STRING_LENGTH: f64 = 400.0;
/// How many times a second the caught-up average takes in the pen's place while the pen waits:
/// the line reaches a still pen in a level's worth of these.
const CATCH_UP_RATE: f64 = 60.0;
/// The longest pause one [`Steady::tick`] counts, in seconds, so a hitch in the frames does not
/// snap the line to the pen.
const MAX_TICK: f64 = 0.1;

/// How a stroke is steadied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SteadyMode {
    Off,
    /// A moving average of the last few samples.
    #[default]
    Average,
    /// A moving average that catches up with a pen that slows down or stops.
    CatchUp,
    /// The line pulled behind the pen on a string.
    String,
}

impl SteadyMode {
    pub const ALL: [Self; 4] = [Self::Off, Self::Average, Self::CatchUp, Self::String];

    /// The name the command line, the MCP server and the preferences use.
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Average => "average",
            Self::CatchUp => "catch-up",
            Self::String => "string",
        }
    }

    /// The mode called `key`, or `None`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

#[derive(Clone, Debug)]
enum Inner {
    Off,
    Average {
        stabilizer: Stabilizer,
        catch_up: bool,
        /// The last sample handed in; a repeat of it moves nothing.
        last: Option<InputSample>,
        /// Catch-up steps owed by time that has passed, a fraction of one at most between ticks.
        owed: f64,
        /// Catch-up steps left before the line is where the pen is.
        behind: u8,
    },
    String {
        /// The string's length in stage units.
        length: f64,
        /// The end of the string, where the line is.
        tail: Option<InputSample>,
        /// The pen, at the other end.
        pen: Option<InputSample>,
    },
}

/// One stroke's steadying: made when the pen goes down, fed every sample, finished when it lifts.
#[derive(Clone, Debug)]
pub struct Steady {
    inner: Inner,
}

impl Steady {
    /// A steadying in `mode`. `level` is the number of samples an average takes (0 or 1 is off);
    /// `string_length` is the string's length in screen pixels (0 is off), and `zoom` how many
    /// screen pixels a stage unit is, since how a hand moves is a matter of the screen.
    pub fn new(mode: SteadyMode, level: u8, string_length: f64, zoom: f64) -> Self {
        let zoom = if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            1.0
        };
        let inner = match mode {
            SteadyMode::Average | SteadyMode::CatchUp if level > 1 => Inner::Average {
                stabilizer: Stabilizer::new(level, true, zoom),
                catch_up: mode == SteadyMode::CatchUp,
                last: None,
                owed: 0.0,
                behind: 0,
            },
            SteadyMode::String if string_length.is_finite() && string_length > 0.0 => {
                Inner::String {
                    length: string_length.min(MAX_STRING_LENGTH) / zoom,
                    tail: None,
                    pen: None,
                }
            }
            _ => Inner::Off,
        };
        Self { inner }
    }

    /// Whether this steadying changes anything.
    pub fn is_on(&self) -> bool {
        !matches!(self.inner, Inner::Off)
    }

    /// Takes the pen's next sample and gives where the line goes, or `None` when the line does
    /// not move: the pen repeated its last sample, or the string is still slack.
    pub fn push(&mut self, sample: InputSample) -> Option<InputSample> {
        match &mut self.inner {
            Inner::Off => Some(sample),
            Inner::Average {
                stabilizer,
                last,
                owed,
                behind,
                ..
            } => {
                if *last == Some(sample) {
                    return None;
                }
                *last = Some(sample);
                *owed = 0.0;
                *behind = stabilizer.level();
                Some(stabilizer.push(sample))
            }
            Inner::String { length, tail, pen } => {
                *pen = Some(sample);
                let Some(end) = tail else {
                    *tail = Some(sample);
                    return Some(sample);
                };
                let (dx, dy) = (sample.x - end.x, sample.y - end.y);
                let reach = dx.hypot(dy);
                if reach <= *length {
                    return None;
                }
                let pulled = 1.0 - *length / reach;
                *end = InputSample {
                    x: end.x + dx * pulled,
                    y: end.y + dy * pulled,
                    pressure: sample.pressure,
                    kind: sample.kind,
                };
                Some(*end)
            }
        }
    }

    /// `seconds` have passed since the last call with the pen down: a catching-up average moves
    /// the line on towards the pen and gives the samples it passed through. Other modes wait for
    /// the pen.
    pub fn tick(&mut self, seconds: f64) -> Vec<InputSample> {
        let Inner::Average {
            stabilizer,
            catch_up: true,
            last: Some(pen),
            owed,
            behind,
        } = &mut self.inner
        else {
            return Vec::new();
        };
        if !(seconds.is_finite() && seconds > 0.0) || *behind == 0 {
            return Vec::new();
        }
        *owed += seconds.min(MAX_TICK) * CATCH_UP_RATE;
        let mut out = Vec::new();
        while *owed >= 1.0 && *behind > 0 {
            *owed -= 1.0;
            *behind -= 1;
            out.push(stabilizer.push(*pen));
        }
        out
    }

    /// Whether the line is still on its way to a pen that has stopped, so the caller keeps
    /// ticking.
    pub fn catching_up(&self) -> bool {
        matches!(
            self.inner,
            Inner::Average {
                catch_up: true,
                behind: 1..,
                ..
            }
        )
    }

    /// The samples that end the stroke when the pen lifts: an average runs on to the pen, a
    /// string stops where its end is.
    pub fn finish(&mut self) -> Vec<InputSample> {
        match &mut self.inner {
            Inner::Average { stabilizer, .. } => stabilizer.finish(),
            Inner::Off | Inner::String { .. } => Vec::new(),
        }
    }

    /// The string from its end, where the line is, to the pen, for drawing on the stage; `None`
    /// unless steadying on a string with the pen down.
    pub fn string(&self) -> Option<(InputSample, InputSample)> {
        match &self.inner {
            Inner::String {
                tail: Some(tail),
                pen: Some(pen),
                ..
            } => Some((*tail, *pen)),
            _ => None,
        }
    }

    /// The string's length in stage units, if this steadies on a string.
    pub fn string_length(&self) -> Option<f64> {
        match &self.inner {
            Inner::String { length, .. } => Some(*length),
            _ => None,
        }
    }
}

/// `samples` as a hand steadied in `mode` draws them, from the pen going down to it lifting. A
/// stroke handed over whole has no screen or time behind it: a stage unit counts as a pixel, and
/// a catching-up average is given no pauses, so it draws as the plain average.
pub fn steady_all(
    samples: &[InputSample],
    mode: SteadyMode,
    level: u8,
    string_length: f64,
) -> Vec<InputSample> {
    let mut steady = Steady::new(mode, level, string_length, 1.0);
    if !steady.is_on() {
        return samples.to_vec();
    }
    let mut out: Vec<InputSample> = samples.iter().filter_map(|s| steady.push(*s)).collect();
    out.extend(steady.finish());
    out
}
