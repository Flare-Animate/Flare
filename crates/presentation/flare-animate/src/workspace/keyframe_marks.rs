//! Marking keyframes with a color, from the menu on a right click of a frame.

use flare_core::Rgba8;
use flare_document::KEYFRAME_MARKS;
use flare_editor::frames;

use super::*;

/// The dot in front of each color's name in the menu: a symbol, not a word.
const DOT: &str = "\u{25cf}";

impl Workspace {
    /// Marks the keyframes of the frames in play (the selected ones, or the keyframe at the
    /// playhead) with `mark`, or takes their marks off with `None`, as one undo step.
    pub fn mark_keyframes(&mut self, mark: Option<Rgba8>) {
        let (Some(scene), Some((id, from, to))) = (self.scene_id(), self.frames_in_play()) else {
            return;
        };
        let Some(layer) = self.layer(id) else { return };
        if layer.is_locked() {
            self.report(tr!(self, "msg-cannot-mark-locked"));
            return;
        }
        let any = layer
            .spans()
            .iter()
            .any(|s| s.start() <= to && u64::from(from) < s.end());
        match frames::mark_keyframes(scene, layer, from, to, mark) {
            Some(commands) => self.run_batch(commands, "mark keyframe"),
            // Every keyframe there is marked so already: nothing to do, and nothing wrong.
            None if any => {}
            None => self.report(tr!(self, "msg-nothing-to-mark")),
        }
    }

    /// A named mark's name in the interface language.
    fn mark_name(&self, name: &str) -> String {
        match name {
            "red" => tr!(self, "msg-mark-red"),
            "orange" => tr!(self, "msg-mark-orange"),
            "yellow" => tr!(self, "msg-mark-yellow"),
            "green" => tr!(self, "msg-mark-green"),
            "cyan" => tr!(self, "msg-mark-cyan"),
            "blue" => tr!(self, "msg-mark-blue"),
            "purple" => tr!(self, "msg-mark-purple"),
            "pink" => tr!(self, "msg-mark-pink"),
            other => other.to_owned(),
        }
    }

    /// Whether the frames in play hold a keyframe that can be marked.
    fn can_mark_keyframes(&self) -> bool {
        let Some((id, from, to)) = self.frames_in_play() else {
            return false;
        };
        self.layer(id).is_some_and(|layer| {
            !layer.is_locked()
                && !layer.is_folder()
                && layer
                    .spans()
                    .iter()
                    .any(|s| s.start() <= to && u64::from(from) < s.end())
        })
    }

    /// The Mark Keyframe submenu: each named color, with a dot of it, and No Mark.
    pub(super) fn mark_menu(&mut self, ui: &mut egui::Ui) {
        let enabled = self.can_mark_keyframes();
        ui.add_enabled_ui(enabled, |ui| {
            ui.menu_button(tr!(self, "msg-frame-mark"), |ui| {
                let text = ui.visuals().text_color();
                for (name, color) in KEYFRAME_MARKS {
                    let mut job = egui::text::LayoutJob::default();
                    let font = egui::FontId::proportional(13.0);
                    let dot = timeline_cells::mark_color(color);
                    job.append(DOT, 0.0, egui::TextFormat::simple(font.clone(), dot));
                    let label = self.mark_name(name);
                    job.append(&label, 6.0, egui::TextFormat::simple(font, text));
                    if ui.button(job).clicked() {
                        self.mark_keyframes(Some(color));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button(tr!(self, "msg-frame-mark-none")).clicked() {
                    self.mark_keyframes(None);
                    ui.close();
                }
            });
        });
    }
}
