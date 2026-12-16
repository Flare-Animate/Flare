//! A sound's settings in Properties > Frame, as Animate's Sound section and its Edit Envelope
//! have them: which frame it starts on, how much is cut from its beginning, and how long of it is
//! heard. Each change is one undo step (`flare_editor::media::move_cue`, `trim_cue`).

use egui::Ui;
use flare_document::SoundTrim;
use flare_editor::media::{self, Track};
use flare_ui::chrome;

use crate::workspace::Workspace;

/// The longest a sound is trimmed to, in seconds: past any sound a document holds.
const MOST_SECONDS: f64 = 3600.0;

impl Workspace {
    /// The sound of the active layer heard at the playhead, if there is one: where it starts,
    /// how it is trimmed, its name and how long the whole sound is, in seconds.
    fn sound_at_playhead(&self) -> Option<(u32, SoundTrim, String, f64)> {
        let layer = self.active_layer()?;
        let per_second = self.document().frame_rate().per_second();
        layer.cues().iter().rev().find_map(|cue| {
            let sound = self.document().sound(cue.sound)?;
            let heard = cue.trim.heard_seconds(sound.seconds());
            let frames = flare_editor::timeline_view::sound_frames(heard, per_second).max(1);
            let end = u64::from(cue.start) + frames;
            (cue.start <= self.frame && u64::from(self.frame) < end).then(|| {
                (
                    cue.start,
                    cue.trim,
                    sound.name().to_owned(),
                    sound.seconds(),
                )
            })
        })
    }

    /// The Sound section of Properties > Frame, when the playhead is on a sound of the active
    /// layer.
    pub(super) fn sound_controls(&mut self, ui: &mut Ui) {
        let (Some((start, trim, name, seconds)), Some(scene), Some(layer)) = (
            self.sound_at_playhead(),
            self.scene_id(),
            self.active_layer().map(|l| l.id()),
        ) else {
            return;
        };
        chrome::section(ui, "hist-import-sound", &tr!(self, "prop-sound"));
        let mut edit = false;
        chrome::row(ui, &tr!(self, "prop-sound"), |ui| {
            ui.label(&name);
            edit = ui
                .selectable_label(self.sound_editor_open(), tr!(self, "prop-sound-edit"))
                .clicked();
        });
        if edit {
            self.toggle_sound_editor();
        }
        // Shown from 1, as the timeline counts.
        let mut first = start + 1;
        chrome::row(ui, &tr!(self, "prop-sound-start"), |ui| {
            ui.add(flare_ui::number_field(&mut first).range(1..=u32::MAX));
        });
        let mut cut = f64::from(trim.skip_ms) / 1000.0;
        chrome::row(ui, &tr!(self, "prop-sound-cut-start"), |ui| {
            ui.add(
                flare_ui::number_field(&mut cut)
                    .range(0.0..=seconds)
                    .speed(0.01)
                    .max_decimals(2)
                    .suffix(" s"),
            );
        });
        let mut whole = trim.length_ms.is_none();
        let mut length = trim
            .length_ms
            .map_or_else(|| trim.heard_seconds(seconds), |ms| f64::from(ms) / 1000.0);
        chrome::row(ui, &tr!(self, "prop-sound-length"), |ui| {
            ui.checkbox(&mut whole, tr!(self, "prop-sound-to-end"));
            if !whole {
                ui.add(
                    flare_ui::number_field(&mut length)
                        .range(0.01..=MOST_SECONDS)
                        .speed(0.01)
                        .max_decimals(2)
                        .suffix(" s"),
                );
            }
        });
        let to_ms = |s: f64| (s.clamp(0.0, MOST_SECONDS) * 1000.0).round() as u32;
        let wanted = SoundTrim {
            skip_ms: to_ms(cut),
            length_ms: (!whole).then(|| to_ms(length).max(10)),
        };
        if wanted != trim {
            match media::trim_cue(self.document(), scene, layer, start, wanted) {
                Ok(commands) => self.run_batch(commands, "trim the sound"),
                Err(error) => self.report(error.to_string()),
            }
            return;
        }
        let to = first.saturating_sub(1);
        if to != start {
            match media::move_cue(
                self.document(),
                scene,
                layer,
                start,
                Track::Layer(layer),
                to,
            ) {
                Ok((commands, _)) => {
                    self.run_batch(commands, "move the sound");
                    // The playhead follows the sound, so its settings stay in view.
                    self.set_frame(to + (self.frame - start));
                }
                Err(error) => self.report(error.to_string()),
            }
        }
    }
}
