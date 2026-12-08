//! Dragging drawn lines with the Selection tool, as Animate does with merged drawing: pressing on
//! the end of a line or a corner moves it, with every line joined there; pressing along a line
//! bends it through the pointer while its ends stay (`flare_tools::reshape`). Only drawing that is
//! not selected is taken; what is selected moves whole. The stage shows the change while the
//! button is held, made with the very batch the release commits, so what is let go is what was
//! shown, as one undo step. Before the press, the pointer shows a corner or a curve beside its
//! arrow to say which a press there would do.

use std::sync::Arc;

use egui::Pos2;
use flare_commands::Command;
use flare_document::Document;
use flare_tools::reshape::{self, Grab};
use glamx::DVec2;

use crate::workspace::drag_preview::{HeldPreview, PreviewKey};
use crate::workspace::*;

/// What a press on drawn lines would do, shown beside the Selection tool's arrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::workspace) enum ReshapeMark {
    /// Move the end or corner under the pointer.
    Corner,
    /// Bend the line under the pointer.
    Curve,
}

impl ReshapeMark {
    pub(in crate::workspace) fn icon(self) -> &'static str {
        match self {
            Self::Corner => "pointer-corner",
            Self::Curve => "pointer-curve",
        }
    }
}

/// Where the mark was last worked out: the document, frame, selection and pointer it is for.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HoverKey {
    context: u64,
    revision: u64,
    frame: u32,
    selection: Option<SpanRef>,
    at: Pos2,
}

/// A line or corner in hand.
#[derive(Default)]
pub(in crate::workspace) struct EdgeBendState {
    /// What was taken, with where the press was and where the pointer is now.
    held: Option<(Grab, Pos2, Pos2)>,
    /// The document the drag would leave.
    preview: Option<HeldPreview>,
    /// The mark for the pointer, worked out again only when the pointer or the drawing changes.
    hover: Option<(HoverKey, Option<ReshapeMark>)>,
}

/// How far a press may move, in handle radii (half of one is 4 screen points), and still be a
/// click that picks the line rather than a drag that reshapes it.
const CLICK_REACH: f32 = 0.5;

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

impl Workspace {
    pub(in crate::workspace) fn edge_bend_held(&self) -> bool {
        self.springs.edge_bend.held.is_some()
    }

    fn reshape_grab(&self, point: Pos2) -> Option<Grab> {
        reshape::grab_at(
            self.document(),
            self.scene_id()?,
            self.frame,
            None,
            stage(point),
            f64::from(self.handle_radius),
        )
    }

    /// Takes hold of the merged corner or edge under `point`, if there is one. Pressing on what
    /// is already selected moves it instead, so the caller asks only when nothing selected is
    /// under the pointer.
    pub(in crate::workspace) fn begin_edge_bend(&mut self, point: Pos2) -> bool {
        self.springs.edge_bend.held = self.reshape_grab(point).map(|grab| (grab, point, point));
        self.springs.edge_bend.held.is_some()
    }

    pub(in crate::workspace) fn update_edge_bend(&mut self, point: Pos2) {
        if let Some((_, _, to)) = &mut self.springs.edge_bend.held {
            *to = point;
        }
    }

    /// Lets go without committing.
    pub(in crate::workspace) fn cancel_edge_bend(&mut self) -> bool {
        self.springs.edge_bend.preview = None;
        self.springs.edge_bend.held.take().is_some()
    }

    /// Commits the drag as one undo step, unless it was cancelled or moved nothing.
    pub(in crate::workspace) fn end_edge_bend(&mut self, cancelled: bool) {
        self.springs.edge_bend.preview = None;
        let Some((grab, from, to)) = self.springs.edge_bend.held.take() else {
            return;
        };
        if cancelled {
            return;
        }
        // A press that hardly moved was a click, though the window system may have called it a
        // drag (a trackpad tap, a pen, a press held a moment): it picks the line, as a click
        // does, so its width and color can be changed in Properties.
        if (to - from).length() < self.handle_radius * CLICK_REACH {
            self.select_at(from, false);
            return;
        }
        let what = match grab {
            Grab::Corner(_) => "move the corner",
            Grab::Edge(_) => "bend the line",
        };
        match self.edge_bend_commands(&grab, from, to) {
            Ok(commands) => self.run_batch(commands, what),
            Err(error) => self.report(error.to_string()),
        }
    }

    fn edge_bend_commands(
        &self,
        grab: &Grab,
        from: Pos2,
        to: Pos2,
    ) -> Result<Vec<Command>, reshape::ReshapeError> {
        let scene = self.scene_id().ok_or(reshape::ReshapeError::Refused)?;
        match grab {
            // A corner moves as far as the pointer did, so a press a little off it does not
            // make it jump to the pointer.
            Grab::Corner(corner) => {
                let to = corner.point + (stage(to) - stage(from));
                reshape::move_corner(self.document(), scene, corner, to)
            }
            Grab::Edge(_) => reshape::drag(self.document(), scene, grab, stage(to)),
        }
    }

    /// The document to draw the stage from while a line is held, with a stamp that tells one
    /// drag from another; `None` when nothing is held or the drag is refused.
    pub(in crate::workspace) fn edge_bend_preview(&mut self) -> Option<(u64, Arc<Document>)> {
        let (grab, from, to) = self
            .springs
            .edge_bend
            .held
            .clone()
            .filter(|(_, a, b)| (*b - *a).length() >= self.handle_radius * CLICK_REACH)?;
        let key = PreviewKey::EdgeBend {
            context: self.context_serial,
            revision: self.active().revision(),
            frame: self.frame,
            from,
            to,
        };
        if let Some(kept) = self
            .springs
            .edge_bend
            .preview
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let document = self
            .edge_bend_commands(&grab, from, to)
            .ok()
            .and_then(|commands| flare_commands::apply_all(self.document(), commands).ok())
            .flatten()
            .map(Arc::new);
        let stamp = self.drag_preview.next_stamp();
        self.springs.edge_bend.preview = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.springs
            .edge_bend
            .preview
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }

    /// Works out the mark for the pointer at `at` on the stage: what a press of the Selection
    /// tool there would take, by the same question the press asks. Nothing while a gesture is
    /// held, with another tool, or over what is selected (a press there moves the selection).
    pub(in crate::workspace) fn update_reshape_mark(&mut self, at: Option<Pos2>) {
        let Some(at) = at.filter(|_| {
            self.tool == Tool::Select
                && self.drag.is_none()
                && self.springs.edge_bend.held.is_none()
        }) else {
            self.springs.edge_bend.hover = None;
            return;
        };
        let key = HoverKey {
            context: self.context_serial,
            revision: self.active().revision(),
            frame: self.frame,
            selection: self.selected,
            at,
        };
        if matches!(self.springs.edge_bend.hover, Some((kept, _)) if kept == key) {
            return;
        }
        let on_selection = self
            .pick(at)
            .is_some_and(|hit| self.selection_all().contains(&hit));
        let mark = if on_selection {
            None
        } else {
            self.reshape_grab(at).map(|grab| match grab {
                Grab::Corner(_) => ReshapeMark::Corner,
                Grab::Edge(_) => ReshapeMark::Curve,
            })
        };
        self.springs.edge_bend.hover = Some((key, mark));
    }

    /// The mark the pointer shows now, if any.
    pub(in crate::workspace) fn reshape_mark(&self) -> Option<ReshapeMark> {
        self.springs.edge_bend.hover.and_then(|(_, mark)| mark)
    }
}
