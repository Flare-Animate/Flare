//! Moving things freely on the timeline, as in a video editor. A sound's bar is dragged like a
//! clip: along its row, onto another layer's row, or onto the empty row under the layers, where
//! it gets a layer of its own. A keyframe (a clip, or a drawing) dragged onto that empty row moves
//! onto a new layer too. An outline shows where it will land (red where it cannot), and letting
//! go moves it as one undo step (`flare_editor::media::move_cue`, `move_to_new_layer`). Clips and
//! sounds show an open hand under the pointer, and a closed one while held.

use egui::{Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind};
use flare_core::LayerId;
use flare_editor::media::{self, Track};
use flare_editor::timeline_view;

use super::timeline::{Layout, ROW};
use super::timeline_layer_drag::Grab;
use super::*;

/// A sound's bar being dragged; the document changes when it is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CueDrag {
    /// The layer whose cue it is, and the frame the cue starts on.
    pub layer: LayerId,
    pub start: u32,
    /// How far into the bar it was grabbed, in frames.
    pub offset: u32,
    /// How many frames the sound lasts, for the outline.
    pub frames: u32,
    /// The frame under the pointer now, and the layer whose row it is over.
    pub frame: u32,
    pub onto: LayerId,
    /// Over the empty row under the layers: it lands on a new layer.
    pub below: bool,
}

/// Where something dragged on the timeline lands: its row (the layers' count for the empty one)
/// and whether that is the empty one, its first frame and length, and whether it can go there.
pub(super) type Landing = ((usize, bool), (u32, u32), bool);

/// Paints where something dragged on the timeline lands: `frames` frames from `start` on row
/// `row`, blue where it fits and red where it does not, with the whole row tinted when it is the
/// empty one under the layers, which becomes a new layer.
pub(super) fn paint_landing(
    painter: &Painter,
    l: &Layout,
    (row, new_row): (usize, bool),
    (start, frames): (u32, u32),
    fits: bool,
) {
    let y = l.row_top(row);
    let x0 = l.frame_x(start as f32);
    let ghost = Rect::from_min_max(
        Pos2::new(x0, y + 2.0),
        Pos2::new(x0 + frames as f32 * l.per_frame, y + ROW - 2.0),
    );
    let color = if fits {
        Color32::from_rgb(40, 120, 255)
    } else {
        Color32::from_rgb(232, 69, 60)
    };
    if new_row {
        let band = Rect::from_min_max(
            Pos2::new(l.labels_left, y),
            Pos2::new(l.rect.max.x, y + ROW),
        );
        painter.rect_filled(band, 0.0, color.gamma_multiply(0.12));
    }
    painter.rect_filled(ghost, 2.0, color.gamma_multiply(0.25));
    painter.rect_stroke(ghost, 2.0, Stroke::new(2.0, color), StrokeKind::Inside);
}

impl Workspace {
    /// The first frame and length of the sound bar of `layer` under frame `frame`: the one that
    /// starts last, which is drawn on top.
    fn cue_at(&self, layer: &flare_document::Layer, frame: u32) -> Option<(u32, u32)> {
        let per_second = self.document().frame_rate().per_second();
        layer.cues().iter().rev().find_map(|cue| {
            let sound = self.document().sound(cue.sound)?;
            let frames = timeline_view::sound_frames(sound.seconds(), per_second).max(1);
            let frames = u32::try_from(frames).unwrap_or(u32::MAX);
            let end = u64::from(cue.start) + u64::from(frames);
            (cue.start <= frame && u64::from(frame) < end).then_some((cue.start, frames))
        })
    }

    /// Takes hold of the sound whose bar is under frame `at` of `layer`'s row. False when there
    /// is none there, or the layer is locked.
    pub(super) fn begin_cue_drag(&mut self, layer: LayerId, at: f32) -> bool {
        if !at.is_finite() || at < 0.0 {
            return false;
        }
        let frame = at.floor() as u32;
        let Some(found) = self.layer(layer).filter(|l| !l.is_locked()) else {
            return false;
        };
        let Some((start, frames)) = self.cue_at(found, frame) else {
            return false;
        };
        self.timeline_grab = Some(Grab::Cue(CueDrag {
            layer,
            start,
            offset: frame - start,
            frames,
            frame,
            onto: layer,
            below: false,
        }));
        true
    }

    /// Follows a held sound or keyframe to `frame`, over `onto`'s row, or over the empty row
    /// under the layers when `below`.
    pub(super) fn follow_free_drag(&mut self, frame: u32, onto: Option<LayerId>, below: bool) {
        match &mut self.timeline_grab {
            Some(Grab::Cue(drag)) => {
                drag.frame = frame;
                drag.below = below;
                if let Some(onto) = onto {
                    drag.onto = onto;
                }
            }
            Some(Grab::Span(drag)) => {
                drag.below = below && matches!(drag.grab, SpanGrab::Move { .. });
            }
            _ => {}
        }
    }

    /// Where a held sound, or a keyframe held over the empty row, would land: its row (the
    /// layers' count for the empty one), whether that is the empty one, its first frame, its
    /// length, and whether it can go there.
    pub(super) fn free_drag_landing(&self, rows: &[(usize, usize)]) -> Option<Landing> {
        match self.timeline_grab {
            Some(Grab::Cue(drag)) => {
                let start = drag.frame.saturating_sub(drag.offset);
                if drag.below {
                    return Some(((rows.len(), true), (start, drag.frames), true));
                }
                let layers = self.document().scenes().first()?.timeline().layers();
                let row = rows
                    .iter()
                    .position(|(i, _)| layers.get(*i).is_some_and(|l| l.id() == drag.onto))?;
                let fits = self.layer(drag.onto).is_some_and(media::takes_sound);
                Some(((row, false), (start, drag.frames), fits))
            }
            Some(Grab::Span(drag)) if drag.below => {
                let SpanGrab::Move { offset } = drag.grab else {
                    return None;
                };
                let span = self
                    .layer(drag.layer)?
                    .spans()
                    .iter()
                    .find(|s| s.start() == drag.start)?;
                let start = drag.frame.saturating_sub(offset);
                Some(((rows.len(), true), (start, span.duration().get()), true))
            }
            _ => None,
        }
    }

    /// Draws where a held sound, or a keyframe held over the empty row, would land.
    pub(super) fn paint_free_drag(&self, painter: &Painter, l: &Layout, rows: &[(usize, usize)]) {
        if let Some((row, at, fits)) = self.free_drag_landing(rows) {
            paint_landing(painter, l, row, at, fits);
        }
    }

    /// Lets go of a held sound: it moves to where it was let go, as one undo step.
    pub(super) fn end_cue_drag(&mut self) {
        let Some(Grab::Cue(drag)) = self.timeline_grab.take() else {
            return;
        };
        let Some(scene) = self.scene_id() else {
            return;
        };
        let to = drag.frame.saturating_sub(drag.offset);
        if !drag.below && drag.onto == drag.layer && to == drag.start {
            return;
        }
        let track = if drag.below {
            Track::NewLayer
        } else {
            Track::Layer(drag.onto)
        };
        match media::move_cue(self.document(), scene, drag.layer, drag.start, track, to) {
            Ok((commands, onto)) => {
                self.run_batch(commands, "move the sound");
                if self.status.is_none() {
                    self.select_layer(onto);
                }
            }
            Err(error) => {
                let message = tr!(
                    self,
                    "media-cannot-move-sound",
                    &[("error", &error.to_string())]
                );
                self.report(message);
            }
        }
    }

    /// Lets go of a keyframe held over the empty row under the layers: it moves onto a new layer
    /// there. False when that is not what is held, so the ordinary drop goes ahead.
    pub(super) fn end_span_below(&mut self) -> bool {
        let Some(Grab::Span(drag)) = self.timeline_grab else {
            return false;
        };
        let SpanGrab::Move { offset } = drag.grab else {
            return false;
        };
        if !drag.below || drag.copy {
            return false;
        }
        self.timeline_grab = None;
        let Some(scene) = self.scene_id() else {
            return true;
        };
        let to = drag.frame.saturating_sub(offset);
        match media::move_to_new_layer(self.document(), scene, drag.layer, drag.start, to) {
            Ok((commands, layer)) => {
                self.run_batch(commands, "move");
                if self.status.is_none() {
                    self.select_layer(layer);
                }
                self.set_frame(self.frame);
                self.validate_selection();
            }
            Err(_) => self.report(self.tr("msg-cannot-move-span")),
        }
        true
    }

    /// The pointer over the frames: a closed hand while a clip or sound is held, an open one
    /// over a clip's body or a sound's bar, to say they can be picked up and moved.
    pub(super) fn free_drag_cursor(
        &self,
        response: &egui::Response,
        l: &Layout,
        rows: &[(usize, usize)],
    ) {
        if matches!(self.timeline_grab, Some(Grab::Cue(_)))
            || matches!(self.timeline_grab, Some(Grab::Span(d)) if matches!(d.grab, SpanGrab::Move { .. }))
        {
            response.ctx.set_cursor_icon(CursorIcon::Grabbing);
            return;
        }
        let Some(p) = response.hover_pos().filter(|p| !l.on_labels(*p)) else {
            return;
        };
        let Some(layer) = l
            .row_at(p)
            .and_then(|i| self.row_layer(rows, i))
            .and_then(|id| self.layer(id))
            .filter(|layer| !layer.is_locked())
        else {
            return;
        };
        let at = l.frame_at(p.x);
        if at < 0.0 {
            return;
        }
        let frame = at.floor() as u32;
        let on_clip = layer.spans().iter().any(|span| {
            span.start() <= frame
                && u64::from(frame) < span.end()
                && timeline_view::clip_of(self.document(), span).is_some()
        });
        let on_sound = !layer
            .spans()
            .iter()
            .any(|s| s.start() <= frame && u64::from(frame) < s.end())
            && self.cue_at(layer, frame).is_some();
        if on_clip || on_sound {
            response.ctx.set_cursor_icon(CursorIcon::Grab);
        }
    }
}
