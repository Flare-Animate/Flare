//! What the desktop shell asks of the workspace.

use flare_dock::{self, LayoutError};
use flare_document::Document;

use super::*;

impl Workspace {
    // ---- dock layout -----------------------------------------------------------------

    /// The workspaces, with the arrangement on screen as the active one's, as JSON, for saving
    /// between sessions.
    pub fn layout_json(&self) -> Result<String, serde_json::Error> {
        // A phone's arrangement is not the person's own: the one saved is the one put away.
        let layout = self.phone_stash.as_ref().unwrap_or(&self.panels.layout);
        flare_dock::workspaces_to_json(&self.panels.workspaces, layout)
    }

    /// Restores saved workspaces (or a layout saved before there were any). An unusable file is
    /// refused and the current arrangement is kept, so a stale or damaged file can never leave the
    /// workspace without a panel.
    pub fn restore_layout(&mut self, json: &str) -> Result<(), LayoutError> {
        let (workspaces, layout) = flare_dock::workspaces_from_json(json)?;
        self.panels.collapsed = false;
        self.panels.menus_collapsed = false;
        self.phone_stash = None;
        self.panels.workspaces = workspaces;
        self.panels.layout = layout;
        self.panels.flyout = None;
        self.panels.folds.clear();
        Ok(())
    }

    /// The workspace in use back as it was built in or saved. Never touches the document.
    pub fn reset_layout(&mut self) {
        self.panels.collapsed = false;
        self.panels.menus_collapsed = false;
        self.phone_stash = None;
        self.panels.layout = self.panels.workspaces.reset();
        self.panels.flyout = None;
        self.panels.folds.clear();
    }

    // ---- menu actions ----------------------------------------------------------------

    /// Tells the workspace a native menu bar is present, so it does not draw its own menu
    /// or handle the menu's shortcuts a second time.
    pub fn set_native_menu(&mut self, native: bool) {
        self.native_menu = native;
    }

    /// What an image export needs, shared not copied: the saved document and the frame on show.
    pub fn image_export(&self) -> (Document, u32) {
        (self.main_document().clone(), self.frame)
    }

    /// Returns (and clears) a request to play the document in an external player.
    pub fn take_test_movie_request(&mut self) -> bool {
        std::mem::take(&mut self.test_movie_requested)
    }

    /// The document as saved, which is what a test movie plays: unlike `document()`, it is
    /// never a symbol's scratch document.
    pub fn main_document(&self) -> &Document {
        self.session.document()
    }

    /// Turns the timeline or the output on and off, as Window > Timeline does in Animate (see
    /// `Layout::toggle_hidden`). Hiding gives the panel's room to the stage, for drawing alone.
    pub(super) fn toggle_pane(&mut self, pane: Pane) {
        // Only the timeline and the output are passed here, and both are always docked.
        let (folds, tree) = (&mut self.panels.folds, &mut self.panels.layout.tree);
        let out_of_sight = folds.any_expanded() && !folds.is_expanded(tree, pane);
        let folded = folds.folded(tree, pane).is_some();
        if self.panels.collapsed || out_of_sight || folded {
            // A panel out of sight is shown, not hidden: the whole dock, the dock as it was
            // before a stack was expanded, or its stack opened.
            self.panels.collapsed = false;
            folds.unexpand();
            folds.unfold(tree, pane, flare_ui::theme::GUTTER);
            let _ = self.panels.layout.set_hidden(pane, false);
        } else {
            let _ = self.panels.layout.toggle_hidden(pane);
        }
    }

    /// Brings a panel's tab to the front of its stack, or opens it beside the strip when it is
    /// kept there.
    pub(super) fn show_pane(&mut self, pane: Pane) {
        self.panels.collapsed = false;
        // Shown wherever it is: docked and brought to the front (docked again if it had been
        // closed), or opened beside the strip.
        if !self.panels.layout.reveal(pane) {
            self.panels.flyout = Some(pane);
        }
        // A panel asked for is shown: an expanded stack that is not its own gives the dock back,
        // and a folded one opens.
        let (folds, tree) = (&mut self.panels.folds, &mut self.panels.layout.tree);
        if !folds.is_expanded(tree, pane) {
            folds.unexpand();
        }
        folds.unfold(tree, pane, flare_ui::theme::GUTTER);
    }
}
