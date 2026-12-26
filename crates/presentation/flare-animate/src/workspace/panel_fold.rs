//! Folding a stack out of the way and expanding one to fill the dock (`flare_dock::Folds`): the
//! buttons at the right of a stack's tabs, a double click on a tab, and the column of icons a
//! stack folded beside the stage shows in place of its panel.

use egui::{Sense, Ui, vec2};
use egui_tiles::{Container, Tile, TileId, Tree};
use flare_dock::{FoldSizes, FoldWay, Folds, Pane};
use flare_ui::{icons, theme};

use super::rail::PanelChange;
use super::*;

/// Two clicks closer than this on a tab are one double click: the first click may have opened a
/// folded stack, and the second must not fold it again.
const DOUBLE_CLICK_SECONDS: f64 = 0.5;

/// A stack's panels: each one's tile and which panel it is.
type StackPanes = Vec<(TileId, Pane)>;

/// What the dock needs of the folds while it is drawn, when the tree is out of the workspace.
#[derive(Default)]
pub(super) struct FoldView {
    /// Each folded stack, which way, and its panels' tiles.
    folded: Vec<(TileId, FoldWay, StackPanes)>,
    /// The stacks that can be folded now.
    foldable: Vec<TileId>,
    expanded: Option<TileId>,
    /// Each panel's tile and its stack. egui_tiles takes a stack out of its tiles while drawing its
    /// tabs, so a tab cannot ask the tiles for its stack then.
    stacks: Vec<(TileId, TileId)>,
}

impl FoldView {
    pub(super) fn of(folds: &Folds, tree: &Tree<Pane>) -> Self {
        let panes_of = |stack: TileId| -> StackPanes {
            match tree.tiles.get(stack) {
                Some(Tile::Container(Container::Tabs(tabs))) => tabs
                    .children
                    .iter()
                    .filter_map(|c| match tree.tiles.get(*c) {
                        Some(Tile::Pane(pane)) => Some((*c, *pane)),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            }
        };
        let folded = folds
            .stacks(tree)
            .into_iter()
            .map(|(stack, way)| (stack, way, panes_of(stack)))
            .collect();
        let all: Vec<TileId> = tree
            .tiles
            .iter()
            .filter_map(|(id, tile)| match tile {
                Tile::Container(Container::Tabs(_)) => Some(*id),
                _ => None,
            })
            .collect();
        let stacks = all
            .iter()
            .flat_map(|stack| panes_of(*stack).into_iter().map(|(tile, _)| (tile, *stack)))
            .collect();
        let foldable = all
            .into_iter()
            .filter(|stack| {
                panes_of(*stack)
                    .first()
                    .is_some_and(|(_, pane)| folds.can_fold(tree, *pane))
            })
            .collect();
        Self {
            folded,
            foldable,
            expanded: folds.expanded_stack(tree),
            stacks,
        }
    }

    /// The stack holding the panel in `tile`.
    pub(super) fn stack_of(&self, tile: TileId) -> Option<TileId> {
        self.stacks
            .iter()
            .find(|(t, _)| *t == tile)
            .map(|(_, s)| *s)
    }

    pub(super) fn is_expanded(&self, stack: TileId) -> bool {
        self.expanded == Some(stack)
    }

    pub(super) fn way(&self, stack: TileId) -> Option<FoldWay> {
        self.folded
            .iter()
            .find(|(s, _, _)| *s == stack)
            .map(|(_, way, _)| *way)
    }

    /// The folded stack showing the panel in `tile`, which way, and its panels.
    pub(super) fn holding(&self, tile: TileId) -> Option<(FoldWay, &[(TileId, Pane)])> {
        self.folded
            .iter()
            .find(|(_, _, panes)| panes.iter().any(|(t, _)| *t == tile))
            .map(|(_, way, panes)| (*way, panes.as_slice()))
    }
}

impl Workspace {
    /// How long a folded stack stays: its row of tabs, or a column as wide as the icon strip.
    pub(super) fn fold_sizes(&self) -> FoldSizes {
        FoldSizes {
            tab_row: touch::tab_bar(self.touch),
            icons: touch::rail_width(self.touch),
        }
    }

    pub(super) fn apply_fold_change(&mut self, change: PanelChange) {
        let gap = theme::GUTTER;
        let (folds, tree) = (&mut self.panels.folds, &mut self.panels.layout.tree);
        match change {
            PanelChange::Fold(pane) => {
                folds.toggle_fold(tree, pane, gap);
            }
            PanelChange::Unfold(pane) => {
                folds.unfold(tree, pane, gap);
            }
            PanelChange::Expand(pane) => {
                folds.expand(tree, pane, gap);
            }
            PanelChange::Unexpand => folds.unexpand(),
            PanelChange::Collapse(_)
            | PanelChange::Dock(_)
            | PanelChange::Hide(_)
            | PanelChange::Float(_)
            | PanelChange::Close(_) => {}
        }
    }

    /// A click on a tab of a stack folded down opens it; a double click on any tab folds its
    /// stack, unless its first click just opened it.
    pub(super) fn fold_on_tab(
        &mut self,
        view: &FoldView,
        tile: TileId,
        pane: Pane,
        response: &egui::Response,
    ) {
        let stack = view.stack_of(tile);
        let now = response.ctx.input(|i| i.time);
        let folded_down = stack.and_then(|s| view.way(s)) == Some(FoldWay::Down);
        if response.clicked() && folded_down {
            self.panels.change = Some(PanelChange::Unfold(pane));
            self.panels.unfolded_at = now;
        } else if response.double_clicked()
            && now - self.panels.unfolded_at > DOUBLE_CLICK_SECONDS
            && stack.is_some_and(|s| view.foldable.contains(&s))
        {
            self.panels.change = Some(PanelChange::Fold(pane));
        }
    }

    /// The fold and expand buttons at the right of a stack's tabs, right to left: one to put the
    /// dock back when the stack is expanded; otherwise expand, then fold or open.
    pub(super) fn fold_buttons(&mut self, ui: &mut Ui, view: &FoldView, stack: TileId, pane: Pane) {
        let button = |ui: &mut Ui, icon, active, enabled, hint: &str| {
            flare_ui::chrome::icon_button(ui, icon, 14.0, active, enabled, hint).clicked()
        };
        if view.expanded == Some(stack) {
            if button(ui, "panel-restore", true, true, &self.tr("dock-unexpand")) {
                self.panels.change = Some(PanelChange::Unexpand);
            }
            return;
        }
        let expand_enabled = view.expanded.is_none();
        if button(
            ui,
            "panel-expand",
            false,
            expand_enabled,
            &self.tr("dock-expand"),
        ) {
            self.panels.change = Some(PanelChange::Expand(pane));
        }
        if view.way(stack).is_some() {
            if button(ui, "panel-minimize", true, true, &self.tr("dock-unfold")) {
                self.panels.change = Some(PanelChange::Unfold(pane));
            }
        } else {
            let can = view.foldable.contains(&stack);
            if button(ui, "panel-minimize", false, can, &self.tr("dock-fold")) {
                self.panels.change = Some(PanelChange::Fold(pane));
            }
        }
    }

    /// A stack folded beside the stage: a column of its panels' icons, each opening the stack
    /// with that panel in front.
    pub(super) fn folded_column(&mut self, ui: &mut Ui, panes: &[(TileId, Pane)]) {
        let (side, icon_size) = (touch::rail_button(self.touch), touch::rail_icon(self.touch));
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, theme::chrome());
        ui.spacing_mut().item_spacing = vec2(0.0, if self.touch { 8.0 } else { 4.0 });
        ui.add_space(4.0);
        for (_, pane) in panes {
            let hint = self.tr(pane.key());
            let response = ui
                .vertical_centered(|ui| {
                    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
                    let hovered = response.hovered();
                    if hovered {
                        ui.painter()
                            .rect_filled(rect, 5.0, theme::hover().gamma_multiply(0.6));
                    }
                    let tint = if hovered {
                        theme::text()
                    } else {
                        theme::text_dim()
                    };
                    let at =
                        egui::Rect::from_center_size(rect.center(), vec2(icon_size, icon_size));
                    icons::image(fold_icon(*pane), icon_size, tint).paint_at(ui, at);
                    response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
                    response.on_hover_text(&hint)
                })
                .inner;
            if response.clicked() {
                self.panels.change = Some(PanelChange::Unfold(*pane));
            }
        }
    }
}

/// A panel's icon in a folded column: its strip icon, or for the timeline and the output, which
/// are never in the strip, one of their own.
fn fold_icon(pane: Pane) -> &'static str {
    pane.rail_icon().unwrap_or(match pane {
        Pane::Timeline => "panel-timeline",
        _ => "panel-dock",
    })
}
