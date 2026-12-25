//! The dock: draws each panel by calling back into the workspace.

use flare_dock::{FoldWay, Pane};

use super::rail::PanelChange;

use super::*;

/// Height of a stack's row of tabs, and the size of the names in it.
pub(super) const TAB_BAR_HEIGHT: f32 = 20.0;
const TAB_TEXT_SIZE: f32 = 11.5;

/// Draws each dock panel by calling back into the workspace.
pub(super) struct Dock<'a> {
    pub(super) workspace: &'a mut Workspace,
    pub(super) folds: super::panel_fold::FoldView,
}

impl egui_tiles::Behavior<Pane> for Dock<'_> {
    fn pane_ui(
        &mut self,
        ui: &mut egui::Ui,
        tile: egui_tiles::TileId,
        pane: &mut Pane,
    ) -> egui_tiles::UiResponse {
        match self.folds.holding(tile) {
            // Folded down to its tabs: there is no room to draw the panel in.
            Some((FoldWay::Down, _)) => {}
            Some((FoldWay::Side, panes)) => {
                let panes = panes.to_vec();
                self.workspace.folded_column(ui, &panes);
            }
            None => self.workspace.pane_contents(ui, *pane),
        }
        egui_tiles::UiResponse::None
    }

    /// A stack folded beside the stage shows a column of icons instead of its tabs.
    fn is_tab_bar_visible(&self, tile_id: egui_tiles::TileId, _tabs: &egui_tiles::Tabs) -> bool {
        self.folds.way(tile_id) != Some(FoldWay::Side)
    }

    /// A right click on the tab of a panel that can be kept in the strip offers to put it there.
    fn on_tab_button(
        &mut self,
        tiles: &mut egui_tiles::Tiles<Pane>,
        tile_id: egui_tiles::TileId,
        button_response: egui::Response,
    ) -> egui::Response {
        let Some(egui_tiles::Tile::Pane(pane)) = tiles.get(tile_id) else {
            return button_response;
        };
        let pane = *pane;
        self.workspace
            .fold_on_tab(&self.folds, tile_id, pane, &button_response);
        // A panel just docked from the strip lights its tab, so the eye finds where it went.
        let glow = self.workspace.arrival_glow(&button_response.ctx, pane);
        if glow > 0.0 {
            let painter = button_response
                .ctx
                .layer_painter(button_response.layer_id)
                .with_clip_rect(button_response.rect);
            super::arrival::paint_glow(&painter, button_response.rect, 2.0, glow);
        }
        let choices: Vec<(&str, PanelChange)> = if pane.can_hide() {
            vec![("dock-hide-panel", PanelChange::Hide(pane))]
        } else if pane.can_collapse() {
            vec![
                ("dock-float-panel", PanelChange::Float(pane)),
                ("strip-collapse-to-icon", PanelChange::Collapse(pane)),
                ("dock-close-panel", PanelChange::Close(pane)),
            ]
        } else {
            Vec::new()
        };
        if !choices.is_empty() {
            let choices: Vec<(String, PanelChange)> = choices
                .into_iter()
                .map(|(key, change)| (self.workspace.tr(key), change))
                .collect();
            button_response.context_menu(|ui| {
                for (label, change) in choices {
                    if ui.button(label).clicked() {
                        self.workspace.panels.change = Some(change);
                        ui.close();
                    }
                }
            });
        }
        button_response
    }

    /// At the right of a stack's tabs, as Animate's panel groups have it: put the panel in front
    /// into the strip (or hide it), fold the stack, expand it.
    fn top_bar_right_ui(
        &mut self,
        tiles: &egui_tiles::Tiles<Pane>,
        ui: &mut egui::Ui,
        tile_id: egui_tiles::TileId,
        tabs: &egui_tiles::Tabs,
        _scroll_offset: &mut f32,
    ) {
        let Some(egui_tiles::Tile::Pane(pane)) = tabs.active.and_then(|a| tiles.get(a)) else {
            return;
        };
        // Hiding or collapsing an expanded stack would leave the dock showing nothing: it is put
        // back first.
        let folds = std::mem::take(&mut self.folds);
        if !folds.is_expanded(tile_id) {
            self.place_button(ui, *pane);
        }
        self.workspace.fold_buttons(ui, &folds, tile_id, *pane);
        self.folds = folds;
    }

    // Panel tabs are labels, smaller than the panel's own text, so the panel reads first.
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        egui::RichText::new(self.workspace.tr(pane.key()))
            .size(TAB_TEXT_SIZE)
            .into()
    }

    /// A stack of one panel keeps its tab, so every panel can be dragged and floated.
    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        flare_dock::simplification()
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        touch::tab_bar(self.workspace.touch)
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        flare_ui::theme::GUTTER
    }

    fn tab_bar_color(&self, _visuals: &egui::Visuals) -> egui::Color32 {
        flare_ui::theme::chrome()
    }

    fn tab_bg_color(
        &self,
        _visuals: &egui::Visuals,
        _tiles: &egui_tiles::Tiles<Pane>,
        _tile_id: egui_tiles::TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            flare_ui::theme::panel()
        } else {
            flare_ui::theme::chrome()
        }
    }

    /// Dock tabs are flat: the raised one is told apart by its fill, not by an outline, which
    /// leaves the outlined, accent-marked segmented control inside panels clearly a different
    /// kind of control.
    fn tab_outline_stroke(
        &self,
        _visuals: &egui::Visuals,
        _tiles: &egui_tiles::Tiles<Pane>,
        _tile_id: egui_tiles::TileId,
        _state: &egui_tiles::TabState,
    ) -> egui::Stroke {
        egui::Stroke::NONE
    }

    fn tab_text_color(
        &self,
        _visuals: &egui::Visuals,
        _tiles: &egui_tiles::Tiles<Pane>,
        _tile_id: egui_tiles::TileId,
        state: &egui_tiles::TabState,
    ) -> egui::Color32 {
        if state.active {
            flare_ui::theme::text()
        } else {
            flare_ui::theme::text_dim()
        }
    }
}

impl Dock<'_> {
    /// The rightmost buttons of a stack's tabs: hide the timeline or the output in its place, or
    /// close another panel, put it into the strip or float it.
    fn place_button(&mut self, ui: &mut egui::Ui, pane: Pane) {
        if pane.can_hide() {
            let hint = self.workspace.tr("dock-hide-panel");
            if flare_ui::chrome::icon_button(ui, "panel-hide", 14.0, false, true, &hint).clicked() {
                self.workspace.panels.change = Some(PanelChange::Hide(pane));
            }
            return;
        }
        if !pane.can_collapse() {
            return;
        }
        // Laid out from the right: close, collapse to an icon, float.
        for (icon, key, change) in [
            ("close", "dock-close-panel", PanelChange::Close(pane)),
            (
                "panel-collapse",
                "strip-collapse-to-icon",
                PanelChange::Collapse(pane),
            ),
            (
                "window-restore",
                "dock-float-panel",
                PanelChange::Float(pane),
            ),
        ] {
            let hint = self.workspace.tr(key);
            if flare_ui::chrome::icon_button(ui, icon, 14.0, false, true, &hint).clicked() {
                self.workspace.panels.change = Some(change);
            }
        }
    }
}

impl Workspace {
    /// What a panel shows, docked or open beside the strip. The stage and the timeline use their
    /// whole area; every other panel keeps its content off the edge. A panel whose content can be
    /// taller than a stack leaves it scrolls: those with a list keep their own scroll area (so a
    /// header stays put), the rest are given one here. The Motion Editor is sized to fit instead,
    /// its graph taking whatever height is left.
    pub(super) fn pane_contents(&mut self, ui: &mut egui::Ui, pane: Pane) {
        let (horizontal, vertical) = flare_ui::theme::PANEL_PADDING;
        let inset = egui::Frame::new().inner_margin(egui::Margin::symmetric(horizontal, vertical));
        let scrolling = |ui: &mut egui::Ui, body: &mut dyn FnMut(&mut egui::Ui)| {
            inset.show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("pane", pane))
                    .auto_shrink(false)
                    .show(ui, |ui| body(ui));
            });
        };
        match pane {
            Pane::Stage => self.stage(ui),
            Pane::Timeline => self.timeline(ui),
            Pane::Tools => self.tools_panel(ui),
            Pane::Library => inset.show(ui, |ui| self.library_panel(ui)).inner,
            Pane::Layers => inset.show(ui, |ui| self.layers_panel(ui)).inner,
            Pane::Properties => inset.show(ui, |ui| self.properties_panel(ui)).inner,
            Pane::Color => scrolling(ui, &mut |ui| self.color_panel(ui)),
            Pane::Align => scrolling(ui, &mut |ui| self.align_panel(ui)),
            Pane::Transform => scrolling(ui, &mut |ui| self.transform_panel(ui)),
            Pane::History => inset.show(ui, |ui| self.history_panel(ui)).inner,
            Pane::Info => scrolling(ui, &mut |ui| self.info_panel(ui)),
            Pane::Output => inset.show(ui, |ui| self.output_panel(ui)).inner,
            Pane::MotionEditor => inset.show(ui, |ui| self.motion_editor_panel(ui)).inner,
            Pane::FindReplace => scrolling(ui, &mut |ui| self.find_replace_panel(ui)),
            Pane::MovieExplorer => scrolling(ui, &mut |ui| self.movie_explorer_panel(ui)),
            Pane::Assets => scrolling(ui, &mut |ui| self.assets_panel(ui)),
            Pane::Swatches => inset.show(ui, |ui| self.swatches_panel(ui)).inner,
            Pane::Mannequin => inset.show(ui, |ui| self.mannequin_panel(ui)).inner,
            Pane::Effects => inset.show(ui, |ui| self.effects_panel(ui)).inner,
            Pane::Shaders => inset.show(ui, |ui| self.shaders_panel(ui)).inner,
            Pane::Rigs => scrolling(ui, &mut |ui| self.rigs_panel(ui)),
            Pane::StopMotion => scrolling(ui, &mut |ui| self.stop_motion_panel(ui)),
            Pane::Game => inset.show(ui, |ui| self.game_panel(ui)).inner,
            Pane::GameHierarchy => inset.show(ui, |ui| self.game_hierarchy_panel(ui)).inner,
            Pane::GameAssets => inset.show(ui, |ui| self.game_assets_panel(ui)).inner,
            Pane::GameInspector => inset.show(ui, |ui| self.game_inspector_panel(ui)).inner,
            Pane::GameEvents => inset.show(ui, |ui| self.game_events_panel(ui)).inner,
            Pane::LayerDepth => inset.show(ui, |ui| self.layer_depth_panel(ui)).inner,
        }
        self.tour_register_pane(pane, ui.max_rect());
    }
}
