//! A whole arrangement: the docked panels and the panels kept as icons in the strip.

use std::collections::HashMap;

use egui_tiles::{Tile, Tree};
use serde::{Deserialize, Serialize};

use crate::arrange::{self, DEFAULT_SIDE, DEFAULT_STRIP};
use crate::migrate;
use crate::{LayoutError, MAX_LAYOUT_BYTES, Pane};

/// Where every panel is: docked in `tree`, an icon in `strip` (top to bottom) that opens the
/// panel beside the strip, a window of its own floating over the workspace (`floating`), or
/// closed until Window brings it back (`closed`). Each panel is in exactly one of the four.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Layout {
    pub tree: Tree<Pane>,
    #[serde(default)]
    pub strip: Vec<Pane>,
    #[serde(default)]
    pub floating: Vec<Floating>,
    #[serde(default)]
    pub closed: Vec<Pane>,
}

/// A panel in a window of its own, where it was left: its top-left corner and its size, in
/// points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    pub pane: Pane,
    pub at: [f32; 2],
    pub size: [f32; 2],
}

/// Properties, Library and Assets on the right; the rest of the side panels in the strip.
pub fn default_layout() -> Layout {
    Layout {
        tree: arrange::arrangement(&DEFAULT_SIDE),
        strip: DEFAULT_STRIP.to_vec(),
        floating: Vec::new(),
        closed: Vec::new(),
    }
}

impl Layout {
    /// Puts every panel that can be kept in the strip and is neither docked nor there at the end
    /// of the strip: a layout saved before a panel existed opens with it there, as Animate adds a
    /// new panel to its icons.
    pub fn add_missing_to_strip(&mut self) {
        for pane in Pane::ALL {
            if pane.can_collapse()
                && !self.in_strip(pane)
                && !self.is_floating(pane)
                && !self.is_closed(pane)
                && arrange::find(&self.tree, pane).is_none()
            {
                self.strip.push(pane);
            }
        }
    }

    /// Brings a panel to view for Window > Library and the like: a docked one is shown and put
    /// in front, its stack shown too; one that is nowhere (closed, or left out of a saved
    /// workspace) is docked beside the side panels. Returns false when it is in the strip, where
    /// it opens beside the strip instead.
    pub fn reveal(&mut self, pane: Pane) -> bool {
        if self.in_strip(pane) {
            return false;
        }
        // A floating panel is in view already; a closed one is docked again below.
        if self.is_floating(pane) {
            return true;
        }
        self.closed.retain(|p| *p != pane);
        let tile = match arrange::find(&self.tree, pane) {
            // A panel left in the tiles but cut off from the root shows nowhere: dock it again.
            Some(tile) if self.reachable(tile) => tile,
            found => {
                if let Some(orphan) = found {
                    self.tree.tiles.remove(orphan);
                }
                arrange::dock_beside_side_stack(&mut self.tree, pane);
                let Some(tile) = arrange::find(&self.tree, pane) else {
                    return false;
                };
                tile
            }
        };
        let mut at = Some(tile);
        while let Some(id) = at {
            self.tree.tiles.set_visible(id, true);
            at = self.tree.tiles.parent_of(id);
        }
        self.tree.make_active(|id, _| id == tile);
        true
    }

    /// Puts a docked panel's tab in front of its stack, as picking a tool does for Properties;
    /// unlike [`Layout::reveal`] it opens nothing: a panel closed, floating, in the strip or in a
    /// hidden stack is left as it is. Returns whether it is in front now.
    pub fn bring_forward(&mut self, pane: Pane) -> bool {
        if self.in_strip(pane) || self.is_floating(pane) || self.is_closed(pane) {
            return false;
        }
        let Some(tile) = arrange::find(&self.tree, pane) else {
            return false;
        };
        if !self.reachable(tile) || !self.tree.tiles.is_visible(tile) {
            return false;
        }
        let Some(parent) = self.tree.tiles.parent_of(tile) else {
            return true;
        };
        if let Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(tabs))) =
            self.tree.tiles.get_mut(parent)
        {
            tabs.set_active(tile);
        }
        true
    }

    /// Whether `tile` hangs from the tree's root.
    fn reachable(&self, tile: egui_tiles::TileId) -> bool {
        let mut at = tile;
        while let Some(parent) = self.tree.tiles.parent_of(at) {
            at = parent;
        }
        self.tree.root() == Some(at)
    }

    /// Whether `pane` is in the strip rather than docked.
    pub fn in_strip(&self, pane: Pane) -> bool {
        self.strip.contains(&pane)
    }

    /// Moves a docked panel to the end of the strip. The tool strip, the stage, the timeline and
    /// the output have no icon and stay docked.
    pub fn collapse(&mut self, pane: Pane) -> Result<(), LayoutError> {
        if !pane.can_collapse() {
            return Err(LayoutError::Invalid(format!(
                "the {} panel cannot be kept in the strip",
                pane.title()
            )));
        }
        if self.in_strip(pane) {
            return Ok(());
        }
        let apart = self.is_floating(pane) || self.is_closed(pane);
        self.floating.retain(|f| f.pane != pane);
        self.closed.retain(|p| *p != pane);
        if arrange::remove(&mut self.tree, pane) || apart {
            self.strip.push(pane);
        }
        Ok(())
    }

    /// Whether `pane` is docked but hidden, giving its room to the stage.
    pub fn is_hidden(&self, pane: Pane) -> bool {
        arrange::find(&self.tree, pane).is_some_and(|tile| !self.tree.tiles.is_visible(tile))
    }

    /// Hides or shows a docked panel in its place. Only the timeline and the output can be hidden
    /// (see [`Pane::can_hide`]); a shown panel comes to the front of its stack.
    pub fn set_hidden(&mut self, pane: Pane, hidden: bool) -> Result<(), LayoutError> {
        if !pane.can_hide() {
            return Err(LayoutError::Invalid(format!(
                "the {} panel cannot be hidden",
                pane.title()
            )));
        }
        let Some(tile) = arrange::find(&self.tree, pane) else {
            return Err(LayoutError::Invalid(format!(
                "the {} panel is not docked",
                pane.title()
            )));
        };
        self.tree.tiles.set_visible(tile, !hidden);
        if !hidden {
            self.tree.make_active(|id, _| id == tile);
        }
        Ok(())
    }

    /// Window > Timeline and Window > Output, which turn their panel on and off as Animate's do:
    /// a hidden panel is shown in front, one in front is hidden, and one behind another tab comes
    /// to the front. Returns whether the panel is shown afterwards.
    pub fn toggle_hidden(&mut self, pane: Pane) -> Result<bool, LayoutError> {
        if self.is_hidden(pane) {
            self.set_hidden(pane, false)?;
            return Ok(true);
        }
        let tile = arrange::find(&self.tree, pane);
        if tile.is_some_and(|tile| self.tree.active_tiles().contains(&tile)) {
            self.set_hidden(pane, true)?;
            return Ok(false);
        }
        self.set_hidden(pane, false)?;
        Ok(true)
    }

    /// Shows every tile but a hidden timeline or output. A layout read from disk is untrusted, and
    /// a hidden stage, tool strip or stack would leave no way to get it back.
    pub(crate) fn show_all_but_hideable(&mut self) {
        let ids: Vec<_> = self.tree.tiles.tile_ids().collect();
        for id in ids {
            let hideable = matches!(self.tree.tiles.get(id), Some(Tile::Pane(p)) if p.can_hide());
            if !hideable {
                self.tree.tiles.set_visible(id, true);
            }
        }
    }

    /// Moves a panel from the strip into the stack on the right, in front.
    pub fn dock(&mut self, pane: Pane) {
        let before = self.strip.len() + self.floating.len();
        self.strip.retain(|p| *p != pane);
        self.floating.retain(|f| f.pane != pane);
        if self.strip.len() + self.floating.len() < before {
            arrange::dock_beside_side_stack(&mut self.tree, pane);
        }
    }
}

/// Every panel appears exactly once, docked or in the strip; the strip holds only panels that can
/// be kept there; and the tree has a root.
pub fn check(layout: &Layout) -> Result<(), LayoutError> {
    if layout.tree.root().is_none() {
        return Err(LayoutError::Invalid("it has no root".into()));
    }
    let mut counts: HashMap<Pane, usize> = HashMap::new();
    for tile in layout.tree.tiles.tiles() {
        if let Tile::Pane(pane) = tile {
            *counts.entry(*pane).or_default() += 1;
        }
    }
    for pane in &layout.strip {
        if !pane.can_collapse() {
            return Err(LayoutError::Invalid(format!(
                "the {} panel cannot be kept in the strip",
                pane.title()
            )));
        }
        *counts.entry(*pane).or_default() += 1;
    }
    let apart = layout
        .floating
        .iter()
        .map(|f| f.pane)
        .chain(layout.closed.iter().copied());
    for pane in apart {
        if !pane.can_collapse() {
            return Err(LayoutError::Invalid(format!(
                "the {} panel cannot float or be closed",
                pane.title()
            )));
        }
        *counts.entry(pane).or_default() += 1;
    }
    for pane in Pane::ALL {
        match counts.get(&pane).copied().unwrap_or(0) {
            1 => {}
            0 => {
                return Err(LayoutError::Invalid(format!(
                    "the {} panel is missing",
                    pane.title()
                )));
            }
            _ => {
                return Err(LayoutError::Invalid(format!(
                    "the {} panel appears more than once",
                    pane.title()
                )));
            }
        }
    }
    Ok(())
}

pub fn to_json(layout: &Layout) -> Result<String, serde_json::Error> {
    serde_json::to_string(layout)
}

/// Parses and validates a saved layout. A file from before the strip holds the docked tree alone;
/// it opens with an empty strip, and an earlier default opens as the current one.
pub fn from_json(json: &str) -> Result<Layout, LayoutError> {
    if json.len() > MAX_LAYOUT_BYTES {
        return Err(LayoutError::TooLarge);
    }
    let value: serde_json::Value = serde_json::from_str(json)?;
    let is_layout = value.get("tree").is_some();
    let mut layout = if is_layout {
        serde_json::from_value::<Layout>(value)?
    } else {
        Layout {
            tree: serde_json::from_value(value)?,
            strip: Vec::new(),
            floating: Vec::new(),
            closed: Vec::new(),
        }
    };
    if !is_layout {
        migrate::add_panels_older_layouts_lack(&mut layout.tree);
    }
    layout.add_missing_to_strip();
    layout.show_all_but_hideable();
    arrange::stack_lone_panels(&mut layout.tree);
    check(&layout)?;
    if !is_layout
        && (migrate::tool_strip_is_beside_the_stage(&layout.tree)
            || migrate::timeline_runs_under_the_side_panels(&layout.tree))
    {
        // An earlier default: it opens as the new one, with nothing to report.
        return Ok(default_layout());
    }
    Ok(layout)
}
