//! Panels keep their size when the window changes size, as Animate's do: the stage takes up the
//! difference. Without this every split shares the window in proportion, so a smaller window
//! squeezes the tool strip narrower than a tool and the panels on the right narrower than their
//! controls, while a large stage keeps space it could give up.

use egui::Rect;
use egui_tiles::{Container, LinearDir, Tile, TileId, Tiles, Tree};

use crate::Pane;

/// The least the stage's side of a split keeps before the panels beside it give way too.
pub const MIN_STAGE_SIDE: f32 = 240.0;

/// The tool strip is never narrower than one tool and its margins.
pub const MIN_TOOL_STRIP: f32 = 36.0;

/// The timeline is never shorter than its tabs (22 points), its toolbar (24 and its margins),
/// the ruler and one layer (20 each): a share of a short window alone left it no layer to see.
/// It can be dragged down to that, as Animate's can, so a scene of one or two layers does not
/// keep an empty band of timeline under them; more layers scroll.
pub const MIN_TIMELINE: f32 = 110.0;

/// Whether `area` is too small to lay the panels out in, so the dock is not drawn there at all:
/// a window minimized, or shrunk by the system while another program is in front, would
/// otherwise give the panels next to nothing, and they would come back that small (the
/// Properties panel a sliver) when the window did. A phone's screen is room enough.
pub fn too_small_for_panels(area: Rect, minimized: bool) -> bool {
    minimized || area.width() < MIN_STAGE_SIDE || area.height() < MIN_TIMELINE
}

/// Called just before `tree` is drawn in `area`, with `gap` between tiles (the dock's
/// `gap_width`). Every split whose size changed since the last draw keeps the size, in points,
/// of each side that does not hold the stage; the side holding the stage gets the rest, down to
/// [`MIN_STAGE_SIDE`]. A split without the stage shares its size in proportion, as before. A
/// tree not drawn yet has no sizes to keep and is left alone.
pub fn keep_panel_sizes(tree: &mut Tree<Pane>, area: Rect, gap: f32) {
    keep_sizes_with(tree, area, gap, &[]);
}

/// [`keep_panel_sizes`], with each tile in `fixed` held at its length along its split: a folded
/// stack (see [`crate::Folds`]).
pub(crate) fn keep_sizes_with(
    tree: &mut Tree<Pane>,
    area: Rect,
    gap: f32,
    fixed: &[(TileId, f32)],
) {
    if let Some(root) = tree.root() {
        fit(&mut tree.tiles, root, area, gap, fixed);
    }
}

fn fit(tiles: &mut Tiles<Pane>, tile: TileId, area: Rect, gap: f32, fixed: &[(TileId, f32)]) {
    let Some(old) = tiles.rect(tile) else {
        return;
    };
    let Some(Tile::Container(container)) = tiles.get(tile) else {
        return;
    };
    match container {
        Container::Linear(linear) => {
            let horizontal = linear.dir == LinearDir::Horizontal;
            let children: Vec<TileId> = linear
                .children
                .iter()
                .copied()
                .filter(|c| tiles.is_visible_in_layout(*c))
                .collect();
            let Some(before) = children
                .iter()
                .map(|c| tiles.rect(*c))
                .collect::<Option<Vec<Rect>>>()
            else {
                return;
            };
            let along = |r: Rect| if horizontal { r.width() } else { r.height() };
            let gaps = gap * children.len().saturating_sub(1) as f32;
            let room = (along(area) - gaps).max(0.0);
            let old_lengths: Vec<f32> = before.iter().map(|r| along(*r)).collect();
            let held: Vec<Option<f32>> = children
                .iter()
                .map(|c| fixed.iter().find(|(t, _)| t == c).map(|(_, l)| *l))
                .collect();
            let least: Vec<f32> = children
                .iter()
                .zip(&held)
                .map(|(c, h)| match h {
                    Some(_) => 0.0,
                    None => least_width(tiles, *c, horizontal),
                })
                .collect();
            let stage = children.iter().position(|c| holds(tiles, *c, Pane::Stage));
            let squeezed = old_lengths.iter().zip(&least).any(|(l, m)| *l + 0.5 < *m);
            let lengths = if (along(area) - along(old)).abs() > 0.5 || squeezed {
                let lengths = lengths_for(&old_lengths, &least, stage, room);
                if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(tile) {
                    for (child, length) in children.iter().zip(&lengths) {
                        linear.shares.set_share(*child, length.max(1.0));
                    }
                }
                lengths
            } else {
                old_lengths
            };
            let lengths = if held.iter().any(Option::is_some) {
                let lengths = lengths_around(&lengths, &held, stage, room);
                if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(tile) {
                    for (child, length) in children.iter().zip(&lengths) {
                        linear.shares.set_share(*child, length.max(1.0));
                    }
                }
                lengths
            } else {
                lengths
            };
            let mut start = if horizontal { area.left() } else { area.top() };
            for (child, length) in children.iter().zip(lengths) {
                let rect = if horizontal {
                    Rect::from_x_y_ranges(start..=start + length, area.y_range())
                } else {
                    Rect::from_x_y_ranges(area.x_range(), start..=start + length)
                };
                fit(tiles, *child, rect, gap, fixed);
                start += length + gap;
            }
        }
        // A tab's panel fills the stack less its row of tabs; that inset stays the same.
        Container::Tabs(tabs) => {
            let children: Vec<TileId> = tabs.children.clone();
            for child in children {
                if let Some(inner) = tiles.rect(child) {
                    let rect = Rect::from_min_max(
                        area.min + (inner.min - old.min),
                        area.max + (inner.max - old.max),
                    );
                    fit(tiles, child, rect, gap, fixed);
                }
            }
        }
        Container::Grid(_) => {}
    }
}

/// The new lengths of a split's children, `old` before, filling `room`. Without the stage
/// (`stage` is its index) they share `room` in proportion. With it, the others keep their
/// lengths, at least `least`, and the stage takes the rest; when that would leave the stage less
/// than [`MIN_STAGE_SIDE`], the others give way in proportion.
pub(crate) fn lengths_for(old: &[f32], least: &[f32], stage: Option<usize>, room: f32) -> Vec<f32> {
    let total: f32 = old.iter().sum();
    let Some(stage) = stage else {
        if total <= 0.0 {
            return vec![room / old.len().max(1) as f32; old.len()];
        }
        return old.iter().map(|l| room * l / total).collect();
    };
    let mut lengths: Vec<f32> = old.iter().zip(least).map(|(l, m)| l.max(*m)).collect();
    lengths[stage] = 0.0;
    let others: f32 = lengths.iter().sum();
    let floor = MIN_STAGE_SIDE.min(room);
    if room - others < floor && others > 0.0 {
        let scale = (room - floor).max(0.0) / others;
        for length in &mut lengths {
            *length *= scale;
        }
    }
    let others: f32 = lengths.iter().sum();
    lengths[stage] = (room - others).max(0.0);
    lengths
}

/// The lengths of a split's children with each `held` one at its length: the stage, when it is
/// open, takes what the held ones give up or ask for, down to [`MIN_STAGE_SIDE`], and the other
/// open ones keep theirs; without it the open ones share what is left in proportion.
pub(crate) fn lengths_around(
    old: &[f32],
    held: &[Option<f32>],
    stage: Option<usize>,
    room: f32,
) -> Vec<f32> {
    let mut lengths = old.to_vec();
    let stage_open = stage.is_some_and(|s| held.get(s).is_some_and(Option::is_none));
    // A stack given back its length still leaves the stage its least.
    let reserve = if stage_open {
        MIN_STAGE_SIDE.min(room)
    } else {
        0.0
    };
    let mut taken = 0.0;
    for (length, hold) in lengths.iter_mut().zip(held) {
        if let Some(hold) = hold {
            *length = hold.clamp(0.0, (room - reserve - taken).max(0.0));
            taken += *length;
        }
    }
    let free = (room - taken).max(0.0);
    let open: Vec<usize> = (0..lengths.len()).filter(|i| held[*i].is_none()).collect();
    if open.is_empty() {
        return lengths;
    }
    match stage.filter(|s| open.contains(s)) {
        Some(stage) => {
            let others = |lengths: &[f32]| -> f32 {
                open.iter()
                    .filter(|i| **i != stage)
                    .map(|i| lengths[*i])
                    .sum()
            };
            let floor = MIN_STAGE_SIDE.min(free);
            let before = others(&lengths);
            if free - before < floor && before > 0.0 {
                let scale = (free - floor).max(0.0) / before;
                for i in open.iter().filter(|i| **i != stage) {
                    lengths[*i] *= scale;
                }
            }
            lengths[stage] = (free - others(&lengths)).max(0.0);
        }
        None => {
            let total: f32 = open.iter().map(|i| old[*i]).sum();
            for i in &open {
                lengths[*i] = if total > 0.0 {
                    free * old[*i] / total
                } else {
                    free / open.len() as f32
                };
            }
        }
    }
    lengths
}

/// Opens `stack`, a child of the row or column `split`, at `length` (a quarter of the split when
/// it had none), as [`lengths_around`] shares the rest, from the sizes last drawn.
pub(crate) fn give_back(
    tiles: &mut Tiles<Pane>,
    split: TileId,
    stack: TileId,
    length: f32,
    gap: f32,
) {
    let Some(Tile::Container(Container::Linear(linear))) = tiles.get(split) else {
        return;
    };
    let horizontal = linear.dir == LinearDir::Horizontal;
    let children: Vec<TileId> = linear
        .children
        .iter()
        .copied()
        .filter(|c| tiles.is_visible_in_layout(*c))
        .collect();
    let (Some(area), Some(rects)) = (
        tiles.rect(split),
        children
            .iter()
            .map(|c| tiles.rect(*c))
            .collect::<Option<Vec<Rect>>>(),
    ) else {
        return;
    };
    let along = |r: Rect| if horizontal { r.width() } else { r.height() };
    let room = (along(area) - gap * children.len().saturating_sub(1) as f32).max(0.0);
    let length = if length > 1.0 { length } else { room / 4.0 };
    let old: Vec<f32> = rects.iter().map(|r| along(*r)).collect();
    let held: Vec<Option<f32>> = children
        .iter()
        .map(|c| (*c == stack).then_some(length))
        .collect();
    let stage = children.iter().position(|c| holds(tiles, *c, Pane::Stage));
    let lengths = lengths_around(&old, &held, stage, room);
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(split) {
        for (child, length) in children.iter().zip(&lengths) {
            linear.shares.set_share(*child, length.max(1.0));
        }
    }
}

/// Whether `tile` is `wanted` or holds it, shown: a hidden timeline asks for no room.
fn holds(tiles: &Tiles<Pane>, tile: TileId, wanted: Pane) -> bool {
    if !tiles.is_visible(tile) {
        return false;
    }
    match tiles.get(tile) {
        Some(Tile::Pane(pane)) => *pane == wanted,
        Some(Tile::Container(container)) => container
            .children()
            .any(|child| holds(tiles, *child, wanted)),
        None => false,
    }
}

/// The least length a split's child takes along it: one tool across for the tool strip, and
/// [`MIN_TIMELINE`] down for the timeline under or over the stage; nothing for the others.
fn least_width(tiles: &Tiles<Pane>, tile: TileId, horizontal: bool) -> f32 {
    match tiles.get(tile) {
        Some(Tile::Pane(Pane::Tools)) if horizontal => MIN_TOOL_STRIP,
        _ if !horizontal
            && holds(tiles, tile, Pane::Timeline)
            && !holds(tiles, tile, Pane::Stage) =>
        {
            MIN_TIMELINE
        }
        _ => 0.0,
    }
}

#[cfg(test)]
#[path = "resize_tests.rs"]
mod tests;
