//! Envelope and Distort in the workspace: Modify > Transform puts a mesh (or a frame) round the
//! selected shapes, and the Free Transform tool shows its handles. A handle is dragged and the
//! shapes bend as it is held (the stage is drawn from the batch the release would commit, as with
//! the other drags), and the release is one undo step (`flare_tools::envelope`). The envelope ends
//! when the selection changes, another tool is picked, or any other edit is made, as Animate's
//! does.

use std::sync::Arc;

use egui::Pos2;
use flare_document::Document;
use flare_document::envelope::{self as geometry, Mesh, corners};
use flare_tools::envelope::{self as bend, BendError, Kind, Session, distort_mesh};
use glamx::DVec2;

use crate::workspace::drag_preview::{HeldPreview, PreviewKey};
use crate::workspace::*;

/// An envelope or distortion open on the selection.
pub(in crate::workspace) struct Open {
    session: Session,
    /// The mesh the shapes are bent by now: the rest mesh until a drag is released.
    mesh: Mesh,
    /// The project's revision after the shapes were last bent by it; any other edit ends it.
    revision: u64,
}

/// A handle in hand: which handle, the mesh as the press found it, and where the press was and
/// where the pointer is now, on the stage.
struct Held {
    index: usize,
    start: Mesh,
    press: Pos2,
    to: Pos2,
}

/// The state of Envelope and Distort.
#[derive(Default)]
pub(in crate::workspace) struct BendState {
    pub(in crate::workspace) open: Option<Open>,
    held: Option<Held>,
    preview: Option<HeldPreview>,
}

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

/// The handles an open bend shows, as (index into the mesh, where it is) for `kind`.
pub(in crate::workspace) fn handles_of(kind: Kind, mesh: &Mesh) -> Vec<(usize, DVec2)> {
    match kind {
        Kind::Envelope => geometry::BOUNDARY.iter().map(|&i| (i, mesh[i])).collect(),
        Kind::Distort => {
            let frame = corners(mesh);
            (0..8)
                .map(|i| (i, geometry::distort_handle(&frame, i)))
                .collect()
        }
    }
}

impl Workspace {
    /// Whether an envelope or distortion is open on the selection.
    pub(in crate::workspace) fn bend_open(&self) -> bool {
        self.springs.bend.open.is_some()
    }

    /// Whether a handle is in hand.
    pub(in crate::workspace) fn bend_held(&self) -> bool {
        self.springs.bend.held.is_some()
    }

    /// The kind and the mesh shown now: the held drag's mesh while one is held, else the open
    /// one's.
    pub(in crate::workspace) fn bend_shown(&self) -> Option<(Kind, Mesh)> {
        let open = self.springs.bend.open.as_ref()?;
        let kind = open.session.kind();
        let mesh = match self.springs.bend.held.as_ref() {
            Some(held) => self.bend_mesh(kind, held).unwrap_or(open.mesh),
            None => open.mesh,
        };
        Some((kind, mesh))
    }

    /// Opens an envelope or a distortion on the selection (Modify > Transform) and picks the Free
    /// Transform tool, which shows its handles.
    pub(in crate::workspace) fn open_bend(&mut self, kind: Kind) {
        let Some(scene) = self.scene_id() else { return };
        let selected = self.selection_all();
        match Session::open(self.document(), scene, &selected, kind) {
            Ok(session) => {
                let mesh = session.rest_mesh();
                let revision = self.active().revision();
                self.set_tool(Tool::FreeTransform);
                self.springs.bend.open = Some(Open {
                    session,
                    mesh,
                    revision,
                });
                let hint = match kind {
                    Kind::Envelope => tr!(self, "bend-status-envelope"),
                    Kind::Distort => tr!(self, "bend-status-distort"),
                };
                self.report(hint);
            }
            Err(error) => {
                let message = self.bend_refusal(&error);
                self.report(message);
            }
        }
    }

    /// The message for a refused bend.
    fn bend_refusal(&self, error: &BendError) -> String {
        match error {
            BendError::NothingSelected => tr!(self, "bend-err-nothing"),
            BendError::NotBendable => tr!(self, "bend-err-not-bendable"),
            BendError::Warped => tr!(self, "bend-err-warped"),
            BendError::NoOutline => tr!(self, "bend-err-no-outline"),
            BendError::Gone => tr!(self, "bend-err-gone"),
            BendError::NoSuchHandle(_) => tr!(self, "bend-err-handle"),
            BendError::TooLarge => tr!(self, "bend-err-too-large"),
        }
    }

    /// Ends the open envelope or distortion when it no longer applies: another tool, another
    /// selection, or an edit that is not its own (an undo, a change elsewhere). Runs every frame,
    /// before the stage takes the pointer.
    pub(in crate::workspace) fn bend_settle(&mut self) {
        let Some(open) = self.springs.bend.open.as_ref() else {
            return;
        };
        let targets = open.session.targets();
        let selected = self.selection_all();
        let same_selection =
            selected.len() == targets.len() && targets.iter().all(|t| selected.contains(t));
        let ended = self.tool != Tool::FreeTransform
            || !same_selection
            || self.active().revision() != open.revision;
        if ended {
            self.springs.bend.open = None;
            self.springs.bend.held = None;
            self.springs.bend.preview = None;
        }
    }

    /// The handle under `point` (stage coordinates), within reach of the pointer.
    fn bend_handle_under(&self, point: Pos2) -> Option<usize> {
        let (kind, mesh) = self.bend_shown()?;
        let reach = f64::from(self.handle_radius) * 1.5;
        handles_of(kind, &mesh)
            .into_iter()
            .map(|(i, at)| (i, at.distance(stage(point))))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// A press with the Free Transform tool while an envelope or distortion is open: a handle is
    /// taken hold of. Returns whether the press was taken.
    pub(in crate::workspace) fn begin_bend(&mut self, point: Pos2) -> bool {
        if self.tool != Tool::FreeTransform || self.springs.bend.open.is_none() {
            return false;
        }
        let Some(index) = self.bend_handle_under(point) else {
            return false;
        };
        let Some(start) = self.springs.bend.open.as_ref().map(|open| open.mesh) else {
            return false;
        };
        self.springs.bend.held = Some(Held {
            index,
            start,
            press: point,
            to: point,
        });
        true
    }

    /// The handle a held drag has in hand, to draw it filled.
    pub(in crate::workspace) fn bend_hot(&self) -> Option<usize> {
        self.springs.bend.held.as_ref().map(|held| held.index)
    }

    /// Follows the pointer while a handle is held.
    pub(in crate::workspace) fn update_bend(&mut self, point: Pos2) {
        if let Some(held) = self.springs.bend.held.as_mut() {
            held.to = point;
        }
    }

    /// The mesh a held handle makes now: the envelope's handle moved by the drag, or the
    /// distortion's frame moved by it (Shift tapers a corner, as the stage's Shift does).
    fn bend_mesh(&self, kind: Kind, held: &Held) -> Option<Mesh> {
        let d = stage(held.to) - stage(held.press);
        match kind {
            Kind::Envelope => Some(geometry::moved(&held.start, held.index, d)),
            Kind::Distort => {
                let frame = corners(&held.start);
                let moved = geometry::distort_moved(&frame, held.index, d, self.uniform_scale);
                Some(distort_mesh(&moved))
            }
        }
    }

    /// The batch a drag would commit, if the open bend can make it.
    fn bend_commands(&self, held: &Held) -> Result<bend::Bent, BendError> {
        let scene = self.scene_id().ok_or(BendError::NothingSelected)?;
        let open = self
            .springs
            .bend
            .open
            .as_ref()
            .ok_or(BendError::NothingSelected)?;
        let mesh = self
            .bend_mesh(open.session.kind(), held)
            .ok_or(BendError::NoSuchHandle(held.index))?;
        open.session.bend(self.document(), scene, &mesh)
    }

    /// Commits the handle's drag as one undo step, or does nothing when it did not move or was
    /// cancelled.
    pub(in crate::workspace) fn end_bend(&mut self, cancelled: bool) {
        self.springs.bend.preview = None;
        let Some(held) = self.springs.bend.held.take() else {
            return;
        };
        if cancelled || held.press == held.to {
            return;
        }
        match self.bend_commands(&held) {
            Ok(bent) => {
                let kind = self.springs.bend.open.as_ref().map(|o| o.session.kind());
                let before = self.active().revision();
                let what = match kind {
                    Some(Kind::Distort) => "distort",
                    _ => "bend with the envelope",
                };
                let mesh = self.bend_mesh(kind.unwrap_or(Kind::Envelope), &held);
                let fills_kept = bent.fills_kept;
                self.run_batch(bent.commands, what);
                if self.active().revision() == before {
                    return;
                }
                let revision = self.active().revision();
                if let (Some(open), Some(mesh)) = (self.springs.bend.open.as_mut(), mesh) {
                    open.mesh = mesh;
                    open.revision = revision;
                }
                if fills_kept > 0 {
                    let count = fills_kept.to_string();
                    let message = tr!(self, "bend-fills-kept", &[("count", count.as_str())]);
                    self.report(message);
                }
            }
            Err(error) => {
                let message = self.bend_refusal(&error);
                self.report(message);
            }
        }
    }

    /// Cancels a handle in hand; returns whether one was.
    pub(in crate::workspace) fn cancel_bend(&mut self) -> bool {
        self.springs.bend.preview = None;
        self.springs.bend.held.take().is_some()
    }

    /// The document to draw the stage from while a handle is held: the batch the release would
    /// commit, applied to a copy that is never put in the history.
    pub(in crate::workspace) fn bend_preview(&mut self) -> Option<(u64, Arc<Document>)> {
        let held = self
            .springs
            .bend
            .held
            .as_ref()
            .filter(|h| h.press != h.to)?;
        let key = PreviewKey::Bend {
            context: self.context_serial,
            revision: self.active().revision(),
            index: held.index,
            from: held.press,
            to: held.to,
            taper: self.uniform_scale,
        };
        if let Some(kept) = self
            .springs
            .bend
            .preview
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let commands = self.bend_commands(held).ok()?.commands;
        let document = flare_commands::apply_all(self.document(), commands)
            .ok()
            .flatten()
            .map(Arc::new);
        let stamp = self.drag_preview.next_stamp();
        self.springs.bend.preview = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.springs
            .bend
            .preview
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }
}
