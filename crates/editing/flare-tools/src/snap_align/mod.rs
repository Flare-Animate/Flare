//! Snap Align: smart guides while a selection is moved. The selection's bounding box lines up
//! with the edges and centres of the other artwork on the frame, within a tolerance in screen
//! pixels, and a guide line is drawn where it lines up. The alignment works on each axis on its
//! own, so a box can line up on one edge horizontally and another vertically at the same time.
//!
//! The snap order follows the snap engine in AniCraft (ADR 0076): a near match wins, and the
//! tolerance is a screen distance, so it feels the same at every zoom. Everything here is bounded:
//! at most [`MAX_TARGETS`] objects are compared and at most [`MAX_LINES`] guide lines come back.

mod targets;

#[cfg(test)]
mod targets_tests;
#[cfg(test)]
mod tests;

use emath::{Rect, Vec2};
use serde::{Deserialize, Serialize};

pub use targets::align_targets;

/// Most other objects a selection is compared with on one drag frame.
pub const MAX_TARGETS: usize = 2_000;
/// Most guide lines drawn for one drag frame.
pub const MAX_LINES: usize = 64;

/// Two stage coordinates closer than this are the same line.
const SAME_LINE: f32 = 0.05;

/// How near an edge or centre must be to snap, in screen pixels at the zoom of the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tolerance {
    Close,
    #[default]
    Normal,
    Distant,
}

impl Tolerance {
    pub const ALL: [Tolerance; 3] = [Tolerance::Close, Tolerance::Normal, Tolerance::Distant];

    /// The reach in screen pixels.
    pub fn screen_pixels(self) -> f32 {
        match self {
            Tolerance::Close => 3.0,
            Tolerance::Normal => 6.0,
            Tolerance::Distant => 12.0,
        }
    }

    /// The position in [`Tolerance::ALL`], for a menu that marks the one in use.
    pub fn index(self) -> u8 {
        match self {
            Tolerance::Close => 0,
            Tolerance::Normal => 1,
            Tolerance::Distant => 2,
        }
    }
}

/// The Snap Align options: whether it is on, what it lines up with, and how near is near enough.
/// These are the editor's working preferences, kept between sessions and never in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlignSettings {
    pub enabled: bool,
    /// Line up the left, right, top and bottom edges.
    pub edges: bool,
    /// Line up the horizontal and vertical centres.
    pub centers: bool,
    pub tolerance: Tolerance,
}

impl Default for AlignSettings {
    fn default() -> Self {
        // Off, as in Animate; the edges and centres are what it lines up with once it is on.
        AlignSettings {
            enabled: false,
            edges: true,
            centers: true,
            tolerance: Tolerance::Normal,
        }
    }
}

/// One guide line: vertical at stage x `at`, or horizontal at stage y `at`, drawn from `from` to
/// `to` along the other axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlignLine {
    pub vertical: bool,
    pub at: f32,
    pub from: f32,
    pub to: f32,
}

/// What Snap Align does to a move: the correction to add to the move, and the lines to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Alignment {
    pub delta: Vec2,
    pub lines: Vec<AlignLine>,
}

/// The values of a rectangle along one axis that can line up: its two edges and its centre,
/// each only when the settings ask for it.
fn axis_values(rect: Rect, vertical: bool, settings: &AlignSettings) -> Vec<f32> {
    let (lo, hi, mid) = if vertical {
        (rect.min.x, rect.max.x, rect.center().x)
    } else {
        (rect.min.y, rect.max.y, rect.center().y)
    };
    let mut values = Vec::with_capacity(3);
    if settings.edges {
        values.extend([lo, hi]);
    }
    if settings.centers {
        values.push(mid);
    }
    values
}

/// The smallest correction along one axis that lines a value of `moving` up with a value of
/// some target within `reach`, or `None`.
fn best_correction(
    moving: &[f32],
    targets: &[Rect],
    vertical: bool,
    settings: &AlignSettings,
    reach: f32,
) -> Option<f32> {
    let mut best: Option<f32> = None;
    for target in targets {
        for value in axis_values(*target, vertical, settings) {
            for &mine in moving {
                let delta = value - mine;
                if delta.abs() <= reach && best.is_none_or(|b| delta.abs() < b.abs()) {
                    best = Some(delta);
                }
            }
        }
    }
    best
}

/// The guide lines for `moved` (the selection's box after the correction) against `targets`:
/// one per line-up, spanning both boxes along the other axis. Lines at the same place merge.
fn lines_for(moved: Rect, targets: &[Rect], settings: &AlignSettings) -> Vec<AlignLine> {
    let mut lines: Vec<AlignLine> = Vec::new();
    for vertical in [true, false] {
        let mine = axis_values(moved, vertical, settings);
        let (mine_lo, mine_hi) = if vertical {
            (moved.min.y, moved.max.y)
        } else {
            (moved.min.x, moved.max.x)
        };
        for target in targets {
            let (lo, hi) = if vertical {
                (target.min.y, target.max.y)
            } else {
                (target.min.x, target.max.x)
            };
            for value in axis_values(*target, vertical, settings) {
                if !mine.iter().any(|m| (m - value).abs() <= SAME_LINE) {
                    continue;
                }
                let from = mine_lo.min(lo);
                let to = mine_hi.max(hi);
                let full = lines.len() >= MAX_LINES;
                match lines
                    .iter_mut()
                    .find(|l| l.vertical == vertical && (l.at - value).abs() <= SAME_LINE)
                {
                    Some(line) => {
                        line.from = line.from.min(from);
                        line.to = line.to.max(to);
                    }
                    None if !full => lines.push(AlignLine {
                        vertical,
                        at: value,
                        from,
                        to,
                    }),
                    None => {}
                }
            }
        }
    }
    lines
}

/// Snap `moving` (the selection's box where it would be dropped) to the `targets`' edges and
/// centres, within the settings' tolerance at `zoom` screen pixels per stage unit.
///
/// `None` when Snap Align is off, there is nothing to line up with, the input is not finite, or
/// nothing lines up. Otherwise the correction to add to the move, and the guide lines for the
/// box after the correction (a line is drawn for every line-up, even one that was already
/// exact).
pub fn align(
    moving: Rect,
    targets: &[Rect],
    settings: &AlignSettings,
    zoom: f32,
) -> Option<Alignment> {
    if !settings.enabled || (!settings.edges && !settings.centers) {
        return None;
    }
    if !zoom.is_finite() || zoom <= 0.0 || !moving.is_finite() {
        return None;
    }
    let targets: Vec<Rect> = targets
        .iter()
        .take(MAX_TARGETS)
        .copied()
        .filter(Rect::is_finite)
        .collect();
    if targets.is_empty() {
        return None;
    }
    let reach = settings.tolerance.screen_pixels() / zoom;
    let correction = |vertical: bool| {
        let mine = axis_values(moving, vertical, settings);
        best_correction(&mine, &targets, vertical, settings, reach).unwrap_or(0.0)
    };
    let delta = Vec2::new(correction(true), correction(false));
    let moved = moving.translate(delta);
    let lines = lines_for(moved, &targets, settings);
    (delta != Vec2::ZERO || !lines.is_empty()).then_some(Alignment { delta, lines })
}
