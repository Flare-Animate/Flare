//! The sound editor: a window with the whole waveform of the sound under the playhead, where a
//! person drags where it starts and where it ends (or slides the kept stretch along the sound)
//! and hears the result, as Animate's Edit Envelope lets one cut a sound. F3 (Split Sound, under
//! Modify, Timeline) cuts the sound in two at the playhead. Each change is one undo step
//! (`flare_editor::media::{trim_cue, split_cue, remove_cue}`).

use std::sync::Arc;

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use flare_audio::{AudioEvent, Excerpt};
use flare_core::LayerId;
use flare_document::{SoundCue, SoundTrim};
use flare_editor::media;

use super::*;

/// The waveform's height and the time ruler's above it, in points.
const WAVE_HEIGHT: f32 = 140.0;
const RULER_HEIGHT: f32 = 18.0;
/// How near, in points, the pointer must be to an edge to take it.
const GRAB: f32 = 7.0;
/// The shortest stretch kept, in seconds.
const SHORTEST: f64 = 0.01;
/// The kept stretch's edges, and what is cut away dimmed over the waveform.
const START_EDGE: Color32 = Color32::from_rgb(70, 190, 110);
const END_EDGE: Color32 = Color32::from_rgb(230, 90, 70);
const CUT_AWAY: Color32 = Color32::from_black_alpha(150);
const PLAYHEAD: Color32 = Color32::from_rgb(240, 60, 60);
const WAVE: Color32 = Color32::from_rgb(232, 158, 72);

/// What a drag on the waveform holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    Start,
    End,
    /// The kept stretch, slid along the sound, `0` seconds into it under the pointer.
    Stretch(f64),
}

/// The window's state: whether it is open, the sound it edits and a drag under way.
#[derive(Default)]
pub(super) struct SoundEditor {
    pub(super) open: bool,
    /// The layer and the frame the edited sound starts on, kept while that sound is there.
    target: Option<(LayerId, u32)>,
    /// The drag under way and the stretch it shows, committed when the button is let go.
    dragging: Option<(Grip, (f64, f64))>,
}

/// The stretch of a sound `seconds` long that `trim` keeps, as start and end in seconds.
pub(super) fn kept(trim: SoundTrim, seconds: f64) -> (f64, f64) {
    let start = trim.skip_seconds().min(seconds);
    (start, start + trim.heard_seconds(seconds))
}

/// The trim that keeps `start..end` of a sound `seconds` long: an end at the sound's own end
/// keeps it "to the end", so lengthening the sound later is not cut short.
pub(super) fn trim_of(start: f64, end: f64, seconds: f64) -> SoundTrim {
    let ms = |s: f64| (s.max(0.0) * 1000.0).round() as u32;
    let start = start.clamp(0.0, (seconds - SHORTEST).max(0.0));
    let end = end.clamp(start + SHORTEST, seconds.max(start + SHORTEST));
    SoundTrim {
        skip_ms: ms(start),
        length_ms: (seconds - end > 0.0005).then(|| ms(end - start).max(10)),
    }
}

/// `seconds` on the nearest whole frame at `per_second`, so a cut falls between two frames.
pub(super) fn on_frame(seconds: f64, per_second: f64) -> f64 {
    (seconds * per_second).round() / per_second
}

/// Which part of the stretch `start..end` a press at `at` seconds takes, `grab` seconds being
/// near enough to an edge: the nearer edge, the stretch itself between them, or the edge on the
/// side of a press outside it.
pub(super) fn grip_at(at: f64, (start, end): (f64, f64), grab: f64) -> Grip {
    let (to_start, to_end) = ((at - start).abs(), (at - end).abs());
    if to_start <= grab || to_end <= grab {
        return if to_start <= to_end {
            Grip::Start
        } else {
            Grip::End
        };
    }
    if at < start {
        Grip::Start
    } else if at > end {
        Grip::End
    } else {
        Grip::Stretch(at - start)
    }
}

/// The stretch `held` becomes when `grip` is dragged to `at` seconds, in a sound `seconds` long.
pub(super) fn dragged(grip: Grip, held: (f64, f64), at: f64, seconds: f64) -> (f64, f64) {
    let (start, end) = held;
    match grip {
        Grip::Start => (at.clamp(0.0, end - SHORTEST), end),
        Grip::End => (start, at.clamp(start + SHORTEST, seconds)),
        Grip::Stretch(into) => {
            let length = end - start;
            let from = (at - into).clamp(0.0, (seconds - length).max(0.0));
            (from, from + length)
        }
    }
}

impl Workspace {
    /// Whether the sound editor is open.
    pub(super) fn sound_editor_open(&self) -> bool {
        self.sound_editor.open
    }

    /// Opens or closes the sound editor.
    pub(super) fn toggle_sound_editor(&mut self) {
        self.sound_editor.open = !self.sound_editor.open;
        self.sound_editor.target = None;
    }

    /// Opens the sound editor on the sound heard on `layer` at `frame`, when one is: a double
    /// click on its bar in the timeline.
    pub(super) fn edit_sound_at(&mut self, layer: LayerId, frame: u32) {
        let Some(scene) = self.scene_id() else { return };
        if let Some(cue) = media::cue_at(self.document(), scene, layer, frame) {
            self.sound_editor.open = true;
            self.sound_editor.target = Some((layer, cue.start));
        }
    }

    /// The sound F3 and the sound editor act on, with its layer: on the selected frames'
    /// layers (or the active layer) the one heard at the playhead; failing that, the one sound
    /// of the timeline heard there, when only one is.
    pub(super) fn sound_here(&self) -> Option<(LayerId, SoundCue)> {
        let scene = self.scene_id()?;
        let document = self.document();
        let mut picked: Vec<LayerId> = match self.frame_range {
            Some(range) => std::iter::once(range.layer)
                .chain(self.frame_range_more.iter().copied())
                .collect(),
            None => self.active_layer().map(|l| l.id()).into_iter().collect(),
        };
        let found = picked.iter().find_map(|&layer| {
            media::cue_at(document, scene, layer, self.frame).map(|cue| (layer, cue))
        });
        if found.is_some() {
            return found;
        }
        picked = document
            .scenes()
            .first()?
            .timeline()
            .layers()
            .iter()
            .map(|l| l.id())
            .collect();
        let mut heard = picked.iter().filter_map(|&layer| {
            media::cue_at(document, scene, layer, self.frame).map(|cue| (layer, cue))
        });
        match (heard.next(), heard.next()) {
            (Some(one), None) => Some(one),
            _ => None,
        }
    }

    /// Whether F3 has a sound to cut: one heard at the playhead that began before it.
    pub(super) fn can_split_sound(&self) -> bool {
        self.sound_here()
            .is_some_and(|(_, cue)| cue.start < self.frame)
    }

    /// F3: the sound under the playhead cut in two at this frame, as one undo step.
    pub(super) fn split_sound(&mut self) {
        let (Some(scene), Some((layer, _))) = (self.scene_id(), self.sound_here()) else {
            return self.report(tr!(self, "msg-sound-split-none"));
        };
        match media::split_cue(self.document(), scene, layer, self.frame) {
            Ok(commands) => self.run_batch(commands, "split the sound"),
            Err(_) => self.report(tr!(self, "msg-sound-split-none")),
        }
    }

    /// The sound the editor shows: the one it was editing while it is still there, else the
    /// one under the playhead.
    fn edited_sound(&mut self) -> Option<(LayerId, SoundCue)> {
        if let Some((layer, start)) = self.sound_editor.target
            && let Some(cue) = self
                .layer(layer)
                .and_then(|l| l.cues().iter().find(|c| c.start == start))
        {
            return Some((layer, *cue));
        }
        let here = self.sound_here();
        self.sound_editor.target = here.map(|(layer, cue)| (layer, cue.start));
        here
    }

    /// The sound editor window, while it is open.
    pub(super) fn sound_editor_window(&mut self, ctx: &egui::Context) {
        if !self.sound_editor.open {
            return;
        }
        let mut open = true;
        egui::Window::new(tr!(self, "msg-sound-editor-title"))
            .id(egui::Id::NULL.with("sound editor"))
            .open(&mut open)
            .default_size([640.0, 260.0])
            .resizable(true)
            .show(ctx, |ui| self.sound_editor_contents(ui));
        self.sound_editor.open &= open;
        if !self.sound_editor.open {
            self.sound_editor.target = None;
        }
    }

    fn sound_editor_contents(&mut self, ui: &mut Ui) {
        let (Some(scene), Some((layer, cue))) = (self.scene_id(), self.edited_sound()) else {
            ui.weak(tr!(self, "msg-sound-editor-none"));
            return;
        };
        let Some(sound) = self.document().sound(cue.sound) else {
            return;
        };
        let (name, seconds) = (sound.name().to_owned(), sound.seconds());
        let per_second = self.document().frame_rate().per_second();
        let whole = format!("{seconds:.2} s");
        ui.label(tr!(
            self,
            "msg-sound-editor-sound",
            &[("name", &name), ("length", &whole)]
        ));
        let saved = kept(cue.trim, seconds);
        let shown = self.sound_editor.dragging.map_or(saved, |(_, s)| s);
        let (canvas, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(200.0), RULER_HEIGHT + WAVE_HEIGHT),
            Sense::click_and_drag(),
        );
        let wave = Rect::from_min_max(
            Pos2::new(canvas.min.x, canvas.min.y + RULER_HEIGHT),
            canvas.max,
        );
        let per_point = seconds / f64::from(wave.width().max(1.0));
        let x_of = |s: f64| wave.min.x + (s / per_point) as f32;
        let at_x = |x: f32| (f64::from(x - wave.min.x) * per_point).clamp(0.0, seconds);
        let free = ui.input(|i| i.modifiers.alt);
        let snap = |s: f64| {
            if free {
                s
            } else {
                on_frame(s, per_second).min(seconds)
            }
        };
        // A drag: which edge or the stretch, then where it goes; let go, it is kept.
        if response.drag_started()
            && let Some(p) = response.interact_pointer_pos()
        {
            let grip = grip_at(at_x(p.x), saved, f64::from(GRAB) * per_point);
            self.sound_editor.dragging = Some((grip, saved));
        }
        if let (Some((grip, _)), Some(p)) =
            (self.sound_editor.dragging, response.interact_pointer_pos())
            && response.dragged()
        {
            let to = dragged(grip, saved, snap(at_x(p.x)), seconds);
            self.sound_editor.dragging = Some((grip, to));
        }
        if response.drag_stopped()
            && let Some((_, (start, end))) = self.sound_editor.dragging.take()
        {
            self.trim_edited(scene, layer, cue, trim_of(start, end, seconds));
        }
        let hover = response
            .hover_pos()
            .map(|p| grip_at(at_x(p.x), shown, f64::from(GRAB) * per_point));
        if let Some(grip) = self.sound_editor.dragging.map(|(g, _)| g).or(hover) {
            ui.ctx().set_cursor_icon(match grip {
                Grip::Stretch(_) => egui::CursorIcon::Grab,
                _ => egui::CursorIcon::ResizeHorizontal,
            });
        }
        let painter = ui.painter_at(canvas);
        painter.rect_filled(wave, 2.0, ui.visuals().extreme_bg_color);
        ruler(
            &painter,
            canvas,
            wave,
            seconds,
            per_point,
            ui.visuals().weak_text_color(),
        );
        if let Some(peaks) = self.sound_peaks(cue.sound) {
            painter.extend(super::timeline_sound::waveform(
                wave.shrink2(Vec2::new(0.0, 4.0)),
                wave,
                peaks,
                per_point,
                Stroke::new(1.0, WAVE),
            ));
        }
        let (start_x, end_x) = (x_of(shown.0), x_of(shown.1));
        for cut in [
            Rect::from_min_max(wave.min, Pos2::new(start_x, wave.max.y)),
            Rect::from_min_max(Pos2::new(end_x, wave.min.y), wave.max),
        ] {
            if cut.width() > 0.0 {
                painter.rect_filled(cut, 0.0, CUT_AWAY);
            }
        }
        for (x, color) in [(start_x, START_EDGE), (end_x, END_EDGE)] {
            painter.line_segment(
                [Pos2::new(x, canvas.min.y), Pos2::new(x, wave.max.y)],
                Stroke::new(2.0, color),
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(x, wave.min.y + 6.0), Vec2::new(8.0, 12.0)),
                2.0,
                color,
            );
        }
        // Where the playhead is in the sound, when it is on it.
        if self.frame >= cue.start {
            let into = shown.0 + f64::from(self.frame - cue.start) / per_second;
            if into <= shown.1 {
                let x = x_of(into);
                painter.line_segment(
                    [Pos2::new(x, wave.min.y), Pos2::new(x, wave.max.y)],
                    Stroke::new(1.0, PLAYHEAD),
                );
            }
        }
        self.sound_editor_fields(ui, scene, layer, cue, shown, seconds, per_second);
    }

    /// The numbers under the waveform and the buttons: hear, stop, whole sound, take away.
    #[allow(clippy::too_many_arguments)]
    fn sound_editor_fields(
        &mut self,
        ui: &mut Ui,
        scene: flare_core::SceneId,
        layer: LayerId,
        cue: SoundCue,
        (start, end): (f64, f64),
        seconds: f64,
        per_second: f64,
    ) {
        let (mut from, mut to) = (start, end);
        ui.horizontal(|ui| {
            ui.label(tr!(self, "msg-sound-editor-start"));
            ui.add(
                flare_ui::number_field(&mut from)
                    .range(0.0..=seconds)
                    .speed(0.01)
                    .max_decimals(2)
                    .suffix(" s"),
            );
            ui.label(tr!(self, "msg-sound-editor-end"));
            ui.add(
                flare_ui::number_field(&mut to)
                    .range(0.0..=seconds)
                    .speed(0.01)
                    .max_decimals(2)
                    .suffix(" s"),
            );
            let frames = flare_editor::timeline_view::sound_frames(end - start, per_second);
            let length = format!("{:.2} s", end - start);
            let frames = frames.to_string();
            ui.weak(tr!(
                self,
                "msg-sound-editor-length",
                &[("length", &length), ("frames", &frames)]
            ));
        });
        if self.sound_editor.dragging.is_none() && (from != start || to != end) {
            self.trim_edited(scene, layer, cue, trim_of(from, to, seconds));
        }
        ui.horizontal(|ui| {
            if ui.button(tr!(self, "msg-sound-editor-hear")).clicked() {
                self.hear_stretch(cue, (start, end));
            }
            if ui.button(tr!(self, "msg-sound-editor-stop")).clicked() {
                self.audio.events.push(AudioEvent::Stop);
            }
            if ui.button(tr!(self, "msg-sound-editor-whole")).clicked() {
                self.trim_edited(scene, layer, cue, SoundTrim::WHOLE);
            }
            if ui.button(tr!(self, "msg-sound-editor-remove")).clicked() {
                match media::remove_cue(self.document(), scene, layer, cue.start) {
                    Ok(commands) => self.run_batch(commands, "remove the sound"),
                    Err(error) => self.report(error.to_string()),
                }
            }
        });
        ui.weak(tr!(self, "msg-sound-editor-hint"));
    }

    fn trim_edited(
        &mut self,
        scene: flare_core::SceneId,
        layer: LayerId,
        cue: SoundCue,
        trim: SoundTrim,
    ) {
        if trim == cue.trim {
            return;
        }
        match media::trim_cue(self.document(), scene, layer, cue.start, trim) {
            Ok(commands) => self.run_batch(commands, "trim the sound"),
            Err(error) => self.report(error.to_string()),
        }
    }

    /// Plays `start..end` of the edited sound on its own, so a cut can be heard before it is
    /// kept.
    fn hear_stretch(&mut self, cue: SoundCue, (start, end): (f64, f64)) {
        let Some(decoded) = self.audio.decoded.get(&cue.sound) else {
            return;
        };
        let audio = Arc::clone(&decoded.audio);
        self.audio.events.push(AudioEvent::Stop);
        self.audio.events.push(AudioEvent::Play {
            audio,
            delay_seconds: 0.0,
            excerpt: Excerpt::slice(start, end - start),
        });
    }
}

/// A tick and its time every so many seconds along the top of the waveform, as far apart as fits.
fn ruler(
    painter: &egui::Painter,
    canvas: Rect,
    wave: Rect,
    seconds: f64,
    per_point: f64,
    color: Color32,
) {
    // The smallest step whose labels stay at least 60 points apart.
    let step = [
        0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0,
    ]
    .into_iter()
    .find(|s| s / per_point >= 60.0)
    .unwrap_or(600.0);
    let mut at = 0.0;
    while at <= seconds {
        let x = wave.min.x + (at / per_point) as f32;
        painter.line_segment(
            [
                Pos2::new(x, canvas.min.y + RULER_HEIGHT - 5.0),
                Pos2::new(x, wave.min.y),
            ],
            Stroke::new(1.0, color),
        );
        let text = if step < 1.0 {
            format!("{at:.2}s")
        } else {
            format!("{at:.0}s")
        };
        painter.text(
            Pos2::new(x + 2.0, canvas.min.y),
            Align2::LEFT_TOP,
            text,
            FontId::proportional(10.0),
            color,
        );
        at += step;
    }
}
