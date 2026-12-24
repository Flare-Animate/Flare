//! Folding a stack out of the way, and expanding one to fill the dock, for when the stage or one
//! panel needs the room for a while. A stack in a column folds down to its row of tabs, as
//! Animate's panel groups do on a double click; a stack in a row folds to a column of its panels'
//! icons. Unfolding gives back the length it had. Expanding hides everything else in the dock
//! while it is drawn, and changes nothing that is saved.

use egui::Rect;
use egui_tiles::{Container, LinearDir, Tile, TileId, Tree};

use crate::arrange::{self, find};
use crate::{Pane, resize};

/// Which way a folded stack went: down to its row of tabs in a column, or to a column of its
/// panels' icons in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldWay {
    Down,
    Side,
}

/// The lengths a folded stack keeps: its row of tabs' height, and its column of icons' width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldSizes {
    pub tab_row: f32,
    pub icons: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fold {
    pane: Pane,
    /// The stack's length along its row or column when it was folded, given back on unfolding.
    length: f32,
}

/// The stacks folded and the one expanded, for the session. A stack is known by a panel in it,
/// which stays the same through a drag and a change of workspace, where a tile's id does not.
#[derive(Clone, Debug, Default)]
pub struct Folds {
    folded: Vec<Fold>,
    expanded: Option<Pane>,
    /// The sizes last drawn are not the arrangement's own: a stack was expanded, or one was just
    /// unfolded.
    settle: bool,
}

/// What expanding a stack hid while the dock is drawn, to show again after.
#[must_use]
#[derive(Debug, Default)]
pub struct Hidden(Vec<TileId>);

/// The stack showing `pane`: the tab container holding it.
pub fn stack_of(tree: &Tree<Pane>, pane: Pane) -> Option<TileId> {
    let tile = find(tree, pane)?;
    let parent = tree.tiles.parent_of(tile)?;
    matches!(
        tree.tiles.get(parent),
        Some(Tile::Container(Container::Tabs(_)))
    )
    .then_some(parent)
}

/// The row or column a stack is in, and which it is.
fn split_of(tree: &Tree<Pane>, stack: TileId) -> Option<(TileId, LinearDir)> {
    let parent = tree.tiles.parent_of(stack)?;
    match tree.tiles.get(parent) {
        Some(Tile::Container(Container::Linear(linear))) => Some((parent, linear.dir)),
        _ => None,
    }
}

fn way(dir: LinearDir) -> FoldWay {
    match dir {
        LinearDir::Vertical => FoldWay::Down,
        LinearDir::Horizontal => FoldWay::Side,
    }
}

impl Folds {
    fn is_stack_folded(&self, tree: &Tree<Pane>, stack: TileId) -> bool {
        self.folded
            .iter()
            .any(|f| stack_of(tree, f.pane) == Some(stack))
    }

    /// Whether `stack`'s row or column keeps something open, besides it, to take its room.
    fn has_open_neighbour(&self, tree: &Tree<Pane>, stack: TileId) -> bool {
        let Some((split, _)) = split_of(tree, stack) else {
            return false;
        };
        let Some(Tile::Container(container)) = tree.tiles.get(split) else {
            return false;
        };
        container.children().any(|child| {
            *child != stack && tree.tiles.is_visible(*child) && !self.is_stack_folded(tree, *child)
        })
    }

    /// How `pane`'s stack is folded, if it is.
    pub fn folded(&self, tree: &Tree<Pane>, pane: Pane) -> Option<FoldWay> {
        let stack = stack_of(tree, pane)?;
        if !self.is_stack_folded(tree, stack) {
            return None;
        }
        split_of(tree, stack).map(|(_, dir)| way(dir))
    }

    /// Whether `pane`'s stack can be folded: nothing is expanded (the sizes drawn then are not
    /// the ones to give back), and it is open and shares a row or column with something that stays
    /// open to take its room.
    pub fn can_fold(&self, tree: &Tree<Pane>, pane: Pane) -> bool {
        self.expanded.is_none()
            && stack_of(tree, pane).is_some_and(|stack| {
                !self.is_stack_folded(tree, stack) && self.has_open_neighbour(tree, stack)
            })
    }

    /// Folds `pane`'s stack out of the way. False, and nothing changes, when it cannot be.
    pub fn fold(&mut self, tree: &Tree<Pane>, pane: Pane) -> bool {
        if !self.can_fold(tree, pane) {
            return false;
        }
        let Some(stack) = stack_of(tree, pane) else {
            return false;
        };
        let length = match (split_of(tree, stack), tree.tiles.rect(stack)) {
            (Some((_, LinearDir::Horizontal)), Some(rect)) => rect.width(),
            (Some((_, LinearDir::Vertical)), Some(rect)) => rect.height(),
            _ => 0.0,
        };
        self.folded.push(Fold { pane, length });
        true
    }

    /// Opens `pane`'s stack at the length it had, with `pane` in front. False when it was not
    /// folded.
    pub fn unfold(&mut self, tree: &mut Tree<Pane>, pane: Pane, gap: f32) -> bool {
        let Some(stack) = stack_of(tree, pane) else {
            return false;
        };
        let Some(fold) = self
            .folded
            .iter()
            .copied()
            .find(|f| stack_of(tree, f.pane) == Some(stack))
        else {
            return false;
        };
        self.folded
            .retain(|f| stack_of(tree, f.pane) != Some(stack));
        if let Some(tile) = find(tree, pane)
            && let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get_mut(stack)
        {
            tabs.set_active(tile);
        }
        if let Some((split, _)) = split_of(tree, stack) {
            resize::give_back(&mut tree.tiles, split, stack, fold.length, gap);
            // The sizes last drawn are the folded ones: laid out from the new shares first, so
            // keeping sizes does not take them for the arrangement and fold the stack again.
            self.settle = true;
        }
        true
    }

    /// Folds `pane`'s stack, or opens it when it is folded. Returns whether it is folded after.
    pub fn toggle_fold(&mut self, tree: &mut Tree<Pane>, pane: Pane, gap: f32) -> bool {
        if self.folded(tree, pane).is_some() {
            self.unfold(tree, pane, gap);
            return false;
        }
        self.fold(tree, pane)
    }

    /// Whether `pane`'s stack is the one filling the dock.
    pub fn is_expanded(&self, tree: &Tree<Pane>, pane: Pane) -> bool {
        let expanded = self.expanded.and_then(|p| stack_of(tree, p));
        expanded.is_some() && expanded == stack_of(tree, pane)
    }

    /// Whether any stack is filling the dock.
    pub fn any_expanded(&self) -> bool {
        self.expanded.is_some()
    }

    /// Makes `pane`'s stack fill the dock until [`Folds::unexpand`]; a folded one opens first.
    /// False when the panel is not in a stack (the stage, the tool strip, or a panel in the strip).
    pub fn expand(&mut self, tree: &mut Tree<Pane>, pane: Pane, gap: f32) -> bool {
        if stack_of(tree, pane).is_none() {
            return false;
        }
        self.unfold(tree, pane, gap);
        self.expanded = Some(pane);
        true
    }

    /// Puts the dock back as it was before a stack was expanded.
    pub fn unexpand(&mut self) {
        if self.expanded.take().is_some() {
            self.settle = true;
        }
    }

    /// Forgets every fold, for an arrangement replaced by another.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Drops folds whose stack is gone or has nothing left open beside it, and an expanded stack
    /// that is gone: a drag can leave either.
    fn prune(&mut self, tree: &Tree<Pane>) {
        let mut seen = Vec::new();
        self.folded.retain(|f| match stack_of(tree, f.pane) {
            Some(stack) if split_of(tree, stack).is_some() && !seen.contains(&stack) => {
                seen.push(stack);
                true
            }
            _ => false,
        });
        while let Some(at) = self.folded.iter().rposition(|f| {
            stack_of(tree, f.pane).is_none_or(|stack| !self.has_open_neighbour(tree, stack))
        }) {
            self.folded.remove(at);
        }
        if self.expanded.is_some_and(|p| stack_of(tree, p).is_none()) {
            self.unexpand();
        }
    }

    /// The stacks folded each way.
    pub fn stacks(&self, tree: &Tree<Pane>) -> Vec<(TileId, FoldWay)> {
        self.folded
            .iter()
            .filter_map(|f| {
                let stack = stack_of(tree, f.pane)?;
                let (_, dir) = split_of(tree, stack)?;
                Some((stack, way(dir)))
            })
            .collect()
    }

    /// The stack filling the dock, if one is.
    pub fn expanded_stack(&self, tree: &Tree<Pane>) -> Option<TileId> {
        self.expanded.and_then(|p| stack_of(tree, p))
    }

    /// Called just before the dock is drawn in `area`: gives every panel its tab row
    /// ([`arrange::stack_lone_panels`]), keeps the panels' sizes ([`crate::keep_panel_sizes`])
    /// with each folded stack at its folded length, and hides all but an expanded stack. Pass
    /// what it returns to [`Folds::after_drawing`].
    pub fn before_drawing(
        &mut self,
        tree: &mut Tree<Pane>,
        area: Rect,
        gap: f32,
        sizes: FoldSizes,
    ) -> Hidden {
        arrange::stack_lone_panels(tree);
        self.prune(tree);
        if let Some(stack) = self.expanded_stack(tree) {
            self.settle = true;
            return hide_all_but(tree, stack);
        }
        if std::mem::take(&mut self.settle) {
            // Laid out from its shares once, the arrangement has its own sizes to keep again.
            return Hidden::default();
        }
        let fixed: Vec<(TileId, f32)> = self
            .stacks(tree)
            .into_iter()
            .map(|(stack, way)| match way {
                FoldWay::Down => (stack, sizes.tab_row),
                FoldWay::Side => (stack, sizes.icons),
            })
            .collect();
        resize::keep_sizes_with(tree, area, gap, &fixed);
        Hidden::default()
    }

    /// Shows again what [`Folds::before_drawing`] hid for an expanded stack.
    pub fn after_drawing(tree: &mut Tree<Pane>, hidden: Hidden) {
        for tile in hidden.0 {
            tree.tiles.set_visible(tile, true);
        }
    }
}

/// Hides every shown tile beside `stack` and beside each container holding it, so it fills the
/// dock; returns them to show again.
fn hide_all_but(tree: &mut Tree<Pane>, stack: TileId) -> Hidden {
    let mut hidden = Vec::new();
    let mut child = stack;
    while let Some(parent) = tree.tiles.parent_of(child) {
        let siblings: Vec<TileId> = match tree.tiles.get(parent) {
            Some(Tile::Container(container)) => container
                .children()
                .copied()
                .filter(|c| *c != child)
                .collect(),
            _ => Vec::new(),
        };
        for sibling in siblings {
            if tree.tiles.is_visible(sibling) {
                tree.tiles.set_visible(sibling, false);
                hidden.push(sibling);
            }
        }
        child = parent;
    }
    Hidden(hidden)
}

#[cfg(test)]
#[path = "fold_tests.rs"]
mod tests;
