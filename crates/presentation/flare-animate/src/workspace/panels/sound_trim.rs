//! A sound's settings in Properties > Frame, as Animate's Sound section and its Edit Envelope
//! have them: which frame it starts on, how much is cut from its beginning, and how long of it is
//! heard, and how much longer it plays at its own pitch. Each change is one undo step
//! (`flare_editor::media::move_cue`, `trim_cue`, `stretch_cue`).

use egui::Ui;
use flare_core::{LayerId, SceneId, SoundId};
use flare_document::{SoundCue, SoundTrim, Stretch};
use flare_editor::media::{self, Track};
use flare_ui::chrome;

use crate::workspace::Workspace;

/// The longest a sound is trimmed to, in seconds: past any sound a document holds.
const MOST_SECONDS: f64 = 3600.0;

impl Workspace {
    /// The row that picks the frame's sound from the library: None or one of its sounds, the one
    /// heard at the playhead (starting on frame `heard`) shown. What was picked, when it changed:
    /// `Some(None)` takes the sound off.
    fn sound_picker(&self, ui: &mut Ui, heard: Option<u32>) -> Option<Option<SoundId>> {
        let current = heard.and_then(|start| {
            let layer = self.active_layer()?;
            Some(layer.cues().iter().find(|c| c.start == start)?.sound)
        });
        let none = tr!(self, "prop-layer-parent-none");
        let name_of = |id: Option<SoundId>| {
            id.and_then(|id| self.document().sound(id))
                .map_or_else(|| none.clone(), |s| s.name().to_owned())
        };
        let mut picked = current;
        chrome::row(ui, &tr!(self, "prop-sound-name"), |ui| {
            egui::ComboBox::from_id_salt("frame_sound")
                .selected_text(name_of(current))
                .width(ui.available_width().min(160.0))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut picked, None, &none);
                    for sound in self.document().sounds() {
                        ui.selectable_value(&mut picked, Some(sound.id()), sound.name());
                    }
                });
        });
        (picked != current).then_some(picked)
    }

    /// Puts `sound` on the frame at the playhead of `layer`, in place of the one heard there
    /// (starting on `heard`), or takes that one off when `sound` is `None`. A new sound starts on
    /// the playhead's keyframe, as a keyframe's sound does in Animate. One undo step.
    pub(in crate::workspace) fn set_frame_sound(
        &mut self,
        scene: flare_core::SceneId,
        layer: flare_core::LayerId,
        heard: Option<u32>,
        sound: Option<SoundId>,
    ) {
        let Some(found) = self.layer(layer) else {
            return;
        };
        let start =
            heard.unwrap_or_else(|| found.span_at(self.frame).map_or(self.frame, |s| s.start()));
        let mut cues: Vec<SoundCue> = found
            .cues()
            .iter()
            .filter(|c| c.start != start)
            .copied()
            .collect();
        cues.extend(sound.map(|sound| SoundCue::new(start, sound)));
        cues.sort_by_key(|c| c.start);
        let what = if sound.is_some() {
            "set the sound"
        } else {
            "delete the sound"
        };
        self.run_batch(
            vec![flare_commands::Command::SetCues { scene, layer, cues }],
            what,
        );
    }

    /// The sound of the active layer heard at the playhead, if there is one: where it starts,
    /// how it is trimmed, its name and how long the whole sound is, in seconds.
    fn sound_at_playhead(&self) -> Option<(u32, SoundTrim, String, f64)> {
        let layer = self.active_layer()?;
        let per_second = self.document().frame_rate().per_second();
        layer.cues().iter().rev().find_map(|cue| {
            let sound = self.document().sound(cue.sound)?;
            let heard = cue.played_seconds(sound.seconds());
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

    /// The Sound section of Properties > Frame, as Animate has it: the sound is a property of the
    /// frame, picked from the library's sounds (or None, which takes it off), and once there,
    /// where it starts and how it is trimmed.
    pub(super) fn sound_controls(&mut self, ui: &mut Ui) {
        let (Some(scene), Some(layer)) = (self.scene_id(), self.active_layer()) else {
            return;
        };
        if !media::takes_sound(layer) {
            return;
        }
        let layer = layer.id();
        if !chrome::section(ui, "sound", &tr!(self, "prop-sound")) {
            return;
        }
        let heard = self.sound_at_playhead();
        if let Some(picked) = self.sound_picker(ui, heard.as_ref().map(|h| h.0)) {
            return self.set_frame_sound(scene, layer, heard.map(|h| h.0), picked);
        }
        let Some((start, trim, _, seconds)) = heard else {
            return;
        };
        let mut edit = false;
        chrome::row(ui, "", |ui| {
            let text = tr!(self, "prop-sound-edit");
            let open = self.sound_editor_open();
            edit = flare_ui::fields::action_button(ui, "waveform", &text, open).clicked();
        });
        if edit {
            self.toggle_sound_editor();
        }
        // Shown from 1, as the timeline counts.
        let mut first = start + 1;
        chrome::row(ui, &tr!(self, "prop-sound-start"), |ui| {
            flare_ui::fields::quiet_number(
                ui,
                None,
                flare_ui::number_field(&mut first).range(1..=u32::MAX),
            );
        });
        let mut cut = f64::from(trim.skip_ms) / 1000.0;
        chrome::row(ui, &tr!(self, "prop-sound-cut-start"), |ui| {
            flare_ui::fields::quiet_number(
                ui,
                None,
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
                flare_ui::fields::quiet_number(
                    ui,
                    None,
                    flare_ui::number_field(&mut length)
                        .range(0.01..=MOST_SECONDS)
                        .speed(0.01)
                        .max_decimals(2)
                        .suffix(" s"),
                );
            }
        });
        self.sound_stretch_row(ui, scene, layer, start);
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

impl Workspace {
    /// How long the sound starting at `start` plays against how long it was recorded, in
    /// percent, at its own pitch: applied when the number is let go or typed, one undo step.
    fn sound_stretch_row(&mut self, ui: &mut Ui, scene: SceneId, layer: LayerId, start: u32) {
        let Some(current) = self
            .layer(layer)
            .and_then(|l| l.cues().iter().find(|c| c.start == start))
            .map(|c| c.stretch)
        else {
            return;
        };
        let id = egui::Id::NULL.with(("stretch percent", layer, start));
        let mut percent = ui
            .data(|d| d.get_temp::<u16>(id))
            .unwrap_or(current.percent());
        let mut done = false;
        chrome::row(ui, &tr!(self, "prop-sound-stretch"), |ui| {
            let r = flare_ui::fields::quiet_number(
                ui,
                None,
                flare_ui::number_field(&mut percent)
                    .range(Stretch::LEAST..=Stretch::MOST)
                    .suffix("%"),
            )
            .on_hover_text(tr!(self, "prop-sound-stretch-hint"));
            done = r.drag_stopped() || r.lost_focus();
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(id, percent));
            }
            if !current.is_none() && ui.small_button("100%").clicked() {
                percent = 100;
                done = true;
            }
        });
        if !done {
            return;
        }
        ui.data_mut(|d| d.remove::<u16>(id));
        let Some(stretch) = Stretch::new(percent) else {
            return;
        };
        match media::stretch_cue(self.document(), scene, layer, start, stretch) {
            Ok(commands) if commands.is_empty() => {}
            Ok(commands) => self.run_batch(commands, "stretch the sound"),
            Err(error) => self.report(error.to_string()),
        }
    }
}
