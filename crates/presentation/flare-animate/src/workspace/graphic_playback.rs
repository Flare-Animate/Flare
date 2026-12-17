//! How the selected Graphic instances play their symbols: Animate's Looping section of Properties.

use flare_document::{Content, PlayMode, Playback, SymbolKind};

use super::*;

impl Workspace {
    /// The selected Graphic instances, each with how many frames its symbol has. Empty when
    /// anything selected is not one (a Movie Clip, a Button, artwork).
    pub(super) fn selected_graphics(&self) -> Vec<(SpanRef, Playback, u32)> {
        let Some(scene) = self.scene_id() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for at in self.selection_all() {
            let Some(Content::Instance(instance)) = ops::find_element(self.document(), scene, at)
            else {
                return Vec::new();
            };
            let Some(symbol) = self.document().symbol(instance.symbol()) else {
                return Vec::new();
            };
            if symbol.kind() != SymbolKind::Graphic {
                return Vec::new();
            }
            let frames = u32::try_from(symbol.timeline().frame_count()).unwrap_or(u32::MAX);
            out.push((at, instance.playback(), frames.max(1)));
        }
        out
    }

    /// The frame setting of the selection when it is one or more instances of Graphics (the first
    /// one's), with the most frames any of their symbols has. A Movie Clip, a Button or artwork
    /// among them gives none.
    pub fn selected_playback(&self) -> Option<(Playback, u32)> {
        let graphics = self.selected_graphics();
        let (_, first, _) = graphics.first()?;
        let frames = graphics.iter().map(|(_, _, f)| *f).max()?;
        Some((*first, frames))
    }

    /// Gives every selected Graphic another frame setting: one undo step. Each first frame is
    /// held inside its own symbol.
    pub fn set_selection_playback(&mut self, playback: Playback) {
        self.change_selection_playback(|_| playback);
    }

    /// Changes the frame setting of every selected Graphic with `change`, which is handed each
    /// one's own: one undo step.
    pub(super) fn change_selection_playback(&mut self, change: impl Fn(Playback) -> Playback) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        let graphics = self.selected_graphics();
        if graphics.is_empty() {
            return self.report(tr!(self, "msg-graphic-only"));
        }
        // Each change replaces its element within its own span; two selected in one span are
        // changed one after the other on the document as it becomes, so both stay.
        let mut document = self.document().clone();
        let mut commands = Vec::new();
        for (at, current, _) in graphics {
            if let Some(more) = ops::set_playback(&document, scene, at, change(current)) {
                if let Ok(Some(next)) = flare_commands::apply_all(&document, more.clone()) {
                    document = next;
                }
                commands.extend(more);
            }
        }
        if !commands.is_empty() {
            self.run_batch(commands, "change how the graphic plays");
        }
    }

    /// The Looping section of the Object tab, for selected Graphics: Single Frame, Play Once and
    /// Loop as buttons, with Reverse beside them for the two that play.
    pub(super) fn looping_section(&mut self, ui: &mut egui::Ui) {
        let Some((current, frames)) = self.selected_playback() else {
            return;
        };
        if !flare_ui::chrome::section(ui, "transport-loop", &tr!(self, "msg-looping")) {
            return;
        }
        let reversed = matches!(
            current.mode,
            PlayMode::LoopReverse | PlayMode::PlayOnceReverse
        );
        let base = forward(current.mode);
        let mut picked = None;
        flare_ui::chrome::row(ui, &tr!(self, "msg-options"), |ui| {
            for (mode, icon, key) in [
                (PlayMode::SingleFrame, "playback-single", "msg-play-single"),
                (PlayMode::PlayOnce, "playback-once", "msg-play-once"),
                (PlayMode::Loop, "transport-loop", "msg-play-loop"),
            ] {
                let hint = self.tr(key);
                if flare_ui::chrome::icon_button(ui, icon, 16.0, base == mode, true, &hint)
                    .clicked()
                {
                    picked = Some(with_reverse(mode, reversed));
                }
            }
            ui.separator();
            let hint = self.tr("msg-play-reverse");
            let plays = base != PlayMode::SingleFrame;
            if flare_ui::chrome::icon_button(ui, "playback-reverse", 16.0, reversed, plays, &hint)
                .clicked()
            {
                picked = Some(with_reverse(base, !reversed));
            }
        });
        if let Some(mode) = picked {
            self.change_selection_playback(|p| Playback { mode, ..p });
        }
        // Counted from 1 on screen, as the timeline counts. Applied on release or Enter, so
        // scrubbing the number is one undo step.
        let mut first = self.playback_first_edit.unwrap_or(current.first_frame) + 1;
        let picker = tr!(self, "msg-frame-picker-title");
        let mut open_picker = false;
        flare_ui::chrome::row(ui, &tr!(self, "msg-first"), |ui| {
            let field = flare_ui::number_field(&mut first).range(1..=frames);
            let response = flare_ui::fields::quiet_number(ui, None, field);
            open_picker = flare_ui::fields::action_button(
                ui,
                "edit-multiple-frames",
                &picker,
                self.graphic_frames.open,
            )
            .clicked();
            if response.changed() {
                self.playback_first_edit = Some(first - 1);
            }
            if (response.drag_stopped() || response.lost_focus())
                && let Some(edited) = self.playback_first_edit.take()
            {
                self.change_selection_playback(|p| Playback {
                    first_frame: edited,
                    ..p
                });
            }
        });
        if open_picker {
            self.toggle_graphic_frames();
        }
    }
}

/// The mode without its Reverse: Loop for Loop Reverse, Play Once for Play Once Reverse.
pub(super) fn forward(mode: PlayMode) -> PlayMode {
    match mode {
        PlayMode::LoopReverse => PlayMode::Loop,
        PlayMode::PlayOnceReverse => PlayMode::PlayOnce,
        other => other,
    }
}

/// `mode` played backwards when `reverse`; a single frame has no direction.
pub(super) fn with_reverse(mode: PlayMode, reverse: bool) -> PlayMode {
    match (forward(mode), reverse) {
        (PlayMode::Loop, true) => PlayMode::LoopReverse,
        (PlayMode::PlayOnce, true) => PlayMode::PlayOnceReverse,
        (other, _) => other,
    }
}
