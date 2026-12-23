//! A picture or video dragged out of the Library onto the timeline, as into a video editor: held
//! over a layer's row, an outline shows the frames the clip will take from the frame under the
//! pointer; held over the empty row under the layers, it shows a new layer there. Let go, the
//! clip is placed (`flare_editor::media::place`), as one undo step. A row that cannot take a clip
//! (a folder, the camera, a locked layer) is outlined in red and takes nothing.

use egui::{Painter, Pos2};
use flare_editor::media::{self, Track};

use super::panels::library_media::MediaDrag;
use super::timeline::Layout;
use super::*;

/// Where a clip held at a point of the timeline would go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ClipDrop {
    pub track: Track,
    pub frame: u32,
    /// The row it is drawn on: a layer's, or the empty one under them.
    pub row: usize,
    /// False over a row that cannot take a clip.
    pub fits: bool,
}

impl Workspace {
    /// Where a clip held at `p` would land: the frame under it (the playhead's over the names),
    /// on that row's layer, or on a new layer under the last one. None over the ruler.
    pub(super) fn clip_drop_at(
        &self,
        l: &Layout,
        rows: &[(usize, usize)],
        p: Pos2,
    ) -> Option<ClipDrop> {
        let row = l.row_at(p)?;
        let frame = if l.on_labels(p) {
            self.frame
        } else {
            l.frame_at(p.x).floor().max(0.0) as u32
        };
        if row >= rows.len() {
            return Some(ClipDrop {
                track: Track::NewLayer,
                frame,
                row: rows.len(),
                fits: true,
            });
        }
        let layer = self.row_layer(rows, row)?;
        Some(ClipDrop {
            track: Track::Layer(layer),
            frame,
            row,
            fits: self.layer(layer).is_some_and(media::takes_clips),
        })
    }

    /// Follows an asset held over the timeline, draws where it would land, and places it there
    /// when it is let go.
    pub(super) fn timeline_media_drop(
        &mut self,
        response: &egui::Response,
        painter: &Painter,
        l: &Layout,
        rows: &[(usize, usize)],
    ) {
        let Some(held) = response.dnd_hover_payload::<MediaDrag>() else {
            return;
        };
        let MediaDrag(asset) = *held;
        let Some(p) = response.ctx.pointer_latest_pos() else {
            return;
        };
        let (Some(drop), Some(scene)) = (self.clip_drop_at(l, rows, p), self.scene_id()) else {
            return;
        };
        let frames = media::clip_frames(self.document(), scene, asset, drop.frame).unwrap_or(1);
        // A sound goes on more kinds of layer than a picture does.
        let fits = match (asset, drop.track) {
            (media::AssetId::Sound(_), Track::Layer(id)) => {
                self.layer(id).is_some_and(media::takes_sound)
            }
            _ => drop.fits,
        };
        let new_row = drop.track == Track::NewLayer;
        super::timeline_free_drag::paint_landing(
            painter,
            l,
            (drop.row, new_row),
            (drop.frame, frames),
            fits,
        );
        if response.dnd_release_payload::<MediaDrag>().is_some() && fits {
            self.place_media(asset, drop.track, drop.frame);
        }
    }

    /// Over a clip's edge the pointer shows it can be dragged sideways: the right edge trims the
    /// end, the left the start, as in a video editor.
    pub(super) fn clip_edge_cursor(
        &self,
        response: &egui::Response,
        l: &Layout,
        rows: &[(usize, usize)],
    ) {
        let Some(p) = response.hover_pos().filter(|p| !l.on_labels(*p)) else {
            return;
        };
        let Some(layer) = l
            .row_at(p)
            .and_then(|i| self.row_layer(rows, i))
            .and_then(|id| self.layer(id))
        else {
            return;
        };
        let at = l.frame_at(p.x);
        let edge = 6.0 / l.per_frame;
        let on_edge = layer.spans().iter().any(|span| {
            let (start, end) = (span.start() as f32, span.end() as f32);
            (start..end).contains(&at)
                && span.duration().get() > 1
                && (end - at <= edge || at - start <= edge)
                && flare_editor::timeline_view::clip_of(self.document(), span).is_some()
        });
        if on_edge {
            response.ctx.set_cursor_icon(egui::CursorIcon::ResizeColumn);
        }
    }

    /// An asset let go on the stage goes on the active layer at the playhead, or a new one. A
    /// sound goes on the active layer whenever it takes one, as Animate puts a sound dropped on
    /// the stage in the current frame, even over a drawing.
    pub(super) fn stage_media_drop(&mut self, response: &egui::Response) {
        if let Some(held) = response.dnd_release_payload::<MediaDrag>() {
            let MediaDrag(asset) = *held;
            self.place_media(asset, self.stage_drop_track(asset), self.frame);
        }
    }

    /// Where an asset let go on the stage goes (see [`Self::stage_media_drop`]).
    pub(super) fn stage_drop_track(&self, asset: media::AssetId) -> Track {
        let active = self.active_layer_id().and_then(|id| self.layer(id));
        match (asset, active) {
            (media::AssetId::Sound(_), Some(layer)) if media::takes_sound(layer) => {
                Track::Layer(layer.id())
            }
            _ => self.media_track(),
        }
    }
}
