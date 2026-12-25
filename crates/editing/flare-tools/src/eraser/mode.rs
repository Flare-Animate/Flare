//! The Eraser's modes, as Animate's Eraser Mode list has them: Erase Normal rubs out fills and
//! lines, Erase Fills only fills, Erase Lines only lines, Erase Selected Fills only the fills of
//! the shapes selected, and Erase Inside only the fill the drag started in. Each rubs a shape's
//! fill and its line apart, so a mode that spares one leaves it as it was.

use std::cell::Cell;

use flare_commands::Command;
use flare_core::{LayerId, Rgba8, SceneId, ShapeId};
use flare_document::{Document, Shape};
use glamx::DVec2;

use super::{Cut, cut, rework};
use crate::common::cut::{Contour, subpaths};

/// The most shapes one rub touches; past it the rest are left, so a crowded frame cannot make a
/// drag unbounded.
pub const MAX_SHAPES_TOUCHED: usize = 4_000;

/// What the Eraser takes, as Animate's Eraser Mode names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EraseMode {
    /// Fills and lines under the eraser.
    #[default]
    Normal,
    /// Fills only; lines stay whole.
    Fills,
    /// Lines only; fills stay whole.
    Lines,
    /// The fills of the shapes selected only.
    SelectedFills,
    /// The fill the drag started on only; nothing else, whatever the eraser passes over.
    Inside,
}

impl EraseMode {
    /// Every mode, in the order the Eraser's list shows them.
    pub const ALL: [Self; 5] = [
        Self::Normal,
        Self::Fills,
        Self::Lines,
        Self::SelectedFills,
        Self::Inside,
    ];

    /// The name the command line and the MCP server take.
    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Fills => "fills",
            Self::Lines => "lines",
            Self::SelectedFills => "selected-fills",
            Self::Inside => "inside",
        }
    }

    /// The mode `name` names, ignoring case; `_` counts as `-`.
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim().replace('_', "-");
        Self::ALL
            .into_iter()
            .find(|mode| mode.name().eq_ignore_ascii_case(&name))
    }
}

/// What a rub is given besides the area: the layer it keeps to, and what the modes that look at
/// the selection or the start of the drag need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rub<'a> {
    /// The layer (or folder) kept to; none reaches every layer the Eraser may change.
    pub only: Option<LayerId>,
    /// The shapes selected, for [`EraseMode::SelectedFills`].
    pub selected: &'a [ShapeId],
    /// Where the drag started, for [`EraseMode::Inside`].
    pub start: Option<DVec2>,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Fill,
    Line,
}

/// The commands that rub out of every shape at `frame` what `mode` takes of the closed outlines
/// `eraser`, on the layers and frame [`erase`](super::erase) works on, as one undo step. Empty
/// when nothing was touched, or when the mode lacks what it needs (no selection, no start).
pub fn erase_mode(
    document: &Document,
    scene: SceneId,
    frame: u32,
    eraser: &[Vec<DVec2>],
    mode: EraseMode,
    rub: Rub<'_>,
) -> Vec<Command> {
    let touched = Cell::new(0usize);
    rework(
        document,
        scene,
        frame,
        rub.only,
        rub.selected,
        |_, _, shape| {
            if touched.get() >= MAX_SHAPES_TOUCHED {
                return Cut::Untouched;
            }
            touched.set(touched.get() + 1);
            match mode {
                EraseMode::Normal => cut(shape, eraser),
                EraseMode::Fills => cut_part(shape, eraser, Part::Fill),
                EraseMode::Lines => cut_part(shape, eraser, Part::Line),
                EraseMode::SelectedFills if rub.selected.contains(&shape.id()) => {
                    cut_part(shape, eraser, Part::Fill)
                }
                EraseMode::Inside if rub.start.is_some_and(|at| fill_holds(shape, at)) => {
                    cut_part(shape, eraser, Part::Fill)
                }
                EraseMode::SelectedFills | EraseMode::Inside => Cut::Untouched,
            }
        },
    )
}

/// The fill of `shape` alone and its line alone, in that order, when it has both a visible fill
/// and a line; `None` when it has one part or neither.
pub(super) fn split(shape: &Shape) -> Option<(Shape, Shape)> {
    let stroke = shape.stroke()?;
    if shape.fill_is_invisible() {
        return None;
    }
    let fill = shape.clone().restroked(None);
    let line = Shape::new(ShapeId::new(), shape.path().to_vec(), Rgba8::TRANSPARENT)
        .ok()?
        .with_stroke(stroke)
        .merged(shape.is_merged());
    Some((fill, line))
}

/// [`cut`] taking `part` of `shape` alone: the other part comes back whole, apart.
fn cut_part(shape: &Shape, eraser: &[Vec<DVec2>], part: Part) -> Cut {
    let Some(stroke) = shape.stroke() else {
        // Nothing but a fill (or nothing visible): Lines has nothing to take.
        return if part == Part::Fill {
            cut(shape, eraser)
        } else {
            Cut::Untouched
        };
    };
    if shape.fill_is_invisible() {
        return if part == Part::Line {
            cut(shape, eraser)
        } else {
            Cut::Untouched
        };
    }
    let fill_only = shape.clone().restroked(None);
    let Some(line_only) = Shape::new(ShapeId::new(), shape.path().to_vec(), Rgba8::TRANSPARENT)
        .ok()
        .map(|s| s.with_stroke(stroke).merged(shape.is_merged()))
    else {
        return Cut::Untouched;
    };
    let (target, spared) = match part {
        Part::Fill => (&fill_only, &line_only),
        Part::Line => (&line_only, &fill_only),
    };
    match cut(target, eraser) {
        Cut::Untouched => Cut::Untouched,
        Cut::Left(mut pieces) => {
            // Drawing order: the fill under its line.
            if part == Part::Fill {
                pieces.push(spared.clone());
            } else {
                pieces.insert(0, spared.clone());
            }
            Cut::Left(pieces)
        }
    }
}

/// Whether `shape` has a visible fill that covers `at` (non-zero winding, every subpath closed
/// as a fill closes it).
fn fill_holds(shape: &Shape, at: DVec2) -> bool {
    if shape.fill_is_invisible() || shape.text().is_some() {
        return false;
    }
    let areas: Vec<Contour> = subpaths(shape.path()).into_iter().map(|(c, _)| c).collect();
    areas.iter().map(|c| winding(c, at)).sum::<i32>() != 0
}

fn winding(contour: &Contour, at: DVec2) -> i32 {
    let mut wn = 0;
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        let side = (b[0] - a[0]) * (at.y - a[1]) - (at.x - a[0]) * (b[1] - a[1]);
        if a[1] <= at.y {
            if b[1] > at.y && side > 0.0 {
                wn += 1;
            }
        } else if b[1] <= at.y && side < 0.0 {
            wn -= 1;
        }
    }
    wn
}
