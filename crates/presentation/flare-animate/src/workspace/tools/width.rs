//! The Width tool in the workspace: the stroke it works on (the selected one, or else the bottom element
//! of the layer at this frame) shows its width points, drag a point's handle
//! to make the stroke wider or narrower there (both sides together, Alt for one side), drag its dot
//! to slide the point along the stroke, or drag the stroke to add a point and size it. Delete takes
//! the chosen point away. The stage shows the stroke as it would be drawn while the pointer is held,
//! made with the very batch the release commits, so what is let go is what was shown; each change
//! is one undo step. The width points themselves are `flare_tools::width`.

use std::sync::Arc;

use egui::{Pos2, Ui};
use flare_document::{
    Content, Document, MAX_WIDTH_FACTOR, ProfilePreset, WidthProfile, place_on_stroke, sections_at,
};
use flare_tools::width::{self, PointEdit, WidthToolError};
use glamx::DVec2;

use crate::workspace::drag_preview::{HeldPreview, PreviewKey};
use crate::workspace::*;

/// How close, in stage units, a press must be to a handle or a dot to take hold of it.
const GRAB_REACH: f64 = 8.0;
/// The radius of a handle's and a dot's mark on the stage, in screen pixels.
pub(super) const MARK: f32 = 4.0;
/// The most subpaths of one stroke that are looked at.
pub(super) const MAX_SUBPATHS: usize = 64;

/// Which part of a width point a press took hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) enum Grip {
    /// A handle on the left (+1) or right (−1) side.
    Side(i8),
    /// The dot on the line: it slides the point along the stroke.
    Along,
}

/// What a press took hold of: a width point's grip, or a place on the stroke where a new point goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) enum Grab {
    Point {
        index: usize,
        grip: Grip,
        sub: usize,
        t: f32,
    },
    Stroke {
        sub: usize,
        t: f32,
    },
}

/// What the Width tool is doing.
#[derive(Default)]
pub(in crate::workspace) struct WidthState {
    /// A press being dragged: where it began and where the pointer is, on the stage.
    drag: Option<(Pos2, Pos2)>,
    /// The stroke the press is on, and what it took hold of.
    pub(in crate::workspace) grab: Option<(SpanRef, Grab)>,
    /// Whether the press sizes one side only (Alt was held).
    one_side: bool,
    /// The point the last press took hold of or made; Delete takes it away.
    pub(in crate::workspace) selected: Option<(SpanRef, usize)>,
    /// The document a held drag would leave, with the drag it was made for.
    preview: Option<HeldPreview>,
}

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

/// A message for a refused width edit, in the interface's words.
pub(super) fn refusal(workspace: &Workspace, error: &WidthToolError) -> String {
    match error {
        WidthToolError::NothingSelected => tr!(workspace, "width-err-nothing"),
        WidthToolError::NoStroke => tr!(workspace, "width-err-no-stroke"),
        WidthToolError::NoSuchPoint => tr!(workspace, "width-err-no-point"),
        WidthToolError::Width(flare_document::WidthError::TooMany) => {
            tr!(workspace, "width-err-too-many")
        }
        WidthToolError::Width(_) => tr!(workspace, "width-err-range"),
    }
}

/// The built-in profiles, as the options offer them, with their interface names.
fn preset_label(workspace: &Workspace, preset: ProfilePreset) -> String {
    match preset {
        ProfilePreset::Uniform => tr!(workspace, "width-preset-uniform"),
        ProfilePreset::TaperBoth => tr!(workspace, "width-preset-taper-both"),
        ProfilePreset::TaperStart => tr!(workspace, "width-preset-taper-start"),
        ProfilePreset::TaperEnd => tr!(workspace, "width-preset-taper-end"),
        ProfilePreset::Bulge => tr!(workspace, "width-preset-bulge"),
        ProfilePreset::Pinch => tr!(workspace, "width-preset-pinch"),
    }
}

/// The widths `profile` has at `t`, or nominal when there is no profile.
fn factors(profile: Option<&WidthProfile>, t: f32) -> (f32, f32) {
    profile.map_or((1.0, 1.0), |p| p.at(t))
}

impl Workspace {
    pub(in crate::workspace) fn width_held(&self) -> bool {
        self.springs.width.drag.is_some()
    }

    /// The stroke the tool works on: the first stroked shape selected, else the bottom element of
    /// the keyframe on the layer drawn on at the current frame, when it is a stroked shape.
    pub(in crate::workspace) fn width_target(&self) -> Option<SpanRef> {
        let scene = self.scene_id()?;
        let document = self.document();
        if let Some(at) = self.stroked_selection().into_iter().next() {
            return Some(at);
        }
        width::element_at(document, scene, self.active_layer_id()?, self.frame, 0)
    }

    /// The selected elements that are shapes with a stroke.
    pub(super) fn stroked_selection(&self) -> Vec<SpanRef> {
        let Some(scene) = self.scene_id() else {
            return Vec::new();
        };
        let document = self.document();
        self.selection_all()
            .into_iter()
            .filter(|at| matches!(ops::find_element(document, scene, *at), Some(Content::Shape(shape)) if shape.stroke().is_some()))
            .collect()
    }

    /// Starts a press at stage point `point` with the Width tool in hand.
    pub(in crate::workspace) fn begin_width(&mut self, point: Pos2) {
        if self.tool != Tool::Width {
            return;
        }
        let grab = self.width_grab_at(point);
        self.springs.width.grab = grab;
        self.springs.width.one_side = self.skew_modifier;
        self.springs.width.drag = Some((point, point));
    }

    pub(in crate::workspace) fn update_width(&mut self, point: Pos2) {
        if let Some((_, to)) = &mut self.springs.width.drag {
            *to = point;
        }
    }

    /// Drops a press without committing it.
    pub(in crate::workspace) fn cancel_width(&mut self) -> bool {
        self.springs.width.preview = None;
        self.springs.width.grab = None;
        self.springs.width.drag.take().is_some()
    }

    /// What a press at `at` takes hold of on the target stroke: a handle or dot of a width point
    /// first, then the stroke itself (where a point would go).
    fn width_grab_at(&self, at: Pos2) -> Option<(SpanRef, Grab)> {
        let scene = self.scene_id()?;
        let target = self.width_target()?;
        let view = width::view(self.document(), scene, target)?;
        let at_stage = stage(at);
        if let Some(profile) = &view.profile {
            for (index, p) in profile.points().iter().enumerate() {
                let queries: Vec<(usize, f32)> = (0..MAX_SUBPATHS).map(|sub| (sub, p.t)).collect();
                for (sub, section) in sections_at(&view.path, &queries).into_iter().enumerate() {
                    let Some((centre, normal)) = section else {
                        break;
                    };
                    let handles = [
                        (
                            centre + normal * f64::from(p.left) * view.half,
                            Grip::Side(1),
                        ),
                        (
                            centre - normal * f64::from(p.right) * view.half,
                            Grip::Side(-1),
                        ),
                        (centre, Grip::Along),
                    ];
                    for (q, grip) in handles {
                        if (q - at_stage).length() <= GRAB_REACH {
                            return Some((
                                target,
                                Grab::Point {
                                    index,
                                    grip,
                                    sub,
                                    t: p.t,
                                },
                            ));
                        }
                    }
                }
            }
        }
        let place = place_on_stroke(&view.path, at_stage)?;
        let (left, right) = factors(view.profile.as_ref(), place.t);
        let reach = f64::from(if place.side > 0 { left } else { right }) * view.half + GRAB_REACH;
        (place.distance <= reach).then_some((
            target,
            Grab::Stroke {
                sub: place.sub,
                t: place.t,
            },
        ))
    }

    /// The batch a drag from its press to `to` makes, and the point it leaves selected.
    fn width_commands(
        &self,
        target: SpanRef,
        grab: Grab,
        to: DVec2,
        one_side: bool,
    ) -> Result<(Vec<flare_commands::Command>, Option<usize>), WidthToolError> {
        let scene = self.scene_id().ok_or(WidthToolError::NothingSelected)?;
        let document = self.document();
        let view = width::view(document, scene, target).ok_or(WidthToolError::NoStroke)?;
        match grab {
            Grab::Point {
                index,
                grip: Grip::Side(side),
                sub,
                t,
            } => {
                let point = view
                    .profile
                    .as_ref()
                    .and_then(|p| p.points().get(index).copied())
                    .ok_or(WidthToolError::NoSuchPoint)?;
                let (centre, normal) = sections_at(&view.path, &[(sub, t)])
                    .into_iter()
                    .flatten()
                    .next()
                    .ok_or(WidthToolError::NoStroke)?;
                let f = ((to - centre).dot(normal) * f64::from(side) / view.half)
                    .clamp(0.0, f64::from(MAX_WIDTH_FACTOR)) as f32;
                let cap = |v: f32| v.clamp(0.0, MAX_WIDTH_FACTOR);
                // Both sides move together, keeping their difference; Alt moves this side alone.
                let (left, right) = match (side > 0, one_side) {
                    (true, true) => (f, point.right),
                    (false, true) => (point.left, f),
                    (true, false) => (f, cap(point.right + f - point.left)),
                    (false, false) => (cap(point.left + f - point.right), f),
                };
                width::edit_point(
                    document,
                    scene,
                    target,
                    PointEdit::Set {
                        index,
                        t: point.t,
                        left: cap(left),
                        right: cap(right),
                    },
                )
            }
            Grab::Point {
                index,
                grip: Grip::Along,
                ..
            } => {
                let point = view
                    .profile
                    .as_ref()
                    .and_then(|p| p.points().get(index).copied())
                    .ok_or(WidthToolError::NoSuchPoint)?;
                let place = place_on_stroke(&view.path, to).ok_or(WidthToolError::NoStroke)?;
                width::edit_point(
                    document,
                    scene,
                    target,
                    PointEdit::Set {
                        index,
                        t: place.t,
                        left: point.left,
                        right: point.right,
                    },
                )
            }
            Grab::Stroke { sub, t } => {
                let (centre, normal) = sections_at(&view.path, &[(sub, t)])
                    .into_iter()
                    .flatten()
                    .next()
                    .ok_or(WidthToolError::NoStroke)?;
                // A new point is sized on both sides by how far the pointer is from the stroke.
                let f = ((to - centre).dot(normal).abs() / view.half)
                    .clamp(0.0, f64::from(MAX_WIDTH_FACTOR)) as f32;
                width::edit_point(
                    document,
                    scene,
                    target,
                    PointEdit::Add {
                        t,
                        left: f,
                        right: f,
                    },
                )
            }
        }
    }

    /// Commits the press as one undo step, unless it was cancelled. A click on a point selects it;
    /// a press that takes hold of nothing does nothing.
    pub(in crate::workspace) fn end_width(&mut self, cancelled: bool) {
        self.springs.width.preview = None;
        let Some((from, to)) = self.springs.width.drag.take() else {
            return;
        };
        let grab = self.springs.width.grab.take();
        if cancelled {
            return;
        }
        let Some((target, grab)) = grab else { return };
        if from == to {
            if let Grab::Point { index, .. } = grab {
                self.springs.width.selected = Some((target, index));
            }
            return;
        }
        match self.width_commands(target, grab, stage(to), self.springs.width.one_side) {
            Ok((commands, index)) => {
                self.springs.width.selected = index.map(|i| (target, i));
                if !commands.is_empty() {
                    self.run_batch(commands, "change the stroke's width");
                }
            }
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
    }

    /// Delete while a width point is chosen takes it away and says so; `false` when none is chosen,
    /// so Delete takes the selection as it does elsewhere.
    pub(in crate::workspace) fn width_remove_selected(&mut self) -> bool {
        if self.tool != Tool::Width {
            return false;
        }
        let Some((at, index)) = self.springs.width.selected.take() else {
            return false;
        };
        let Some(scene) = self.scene_id() else {
            return false;
        };
        match width::edit_point(self.document(), scene, at, PointEdit::Remove { index }) {
            Ok((commands, _)) => {
                self.run_batch(commands, "remove the width point");
                let text = tr!(self, "width-removed");
                self.report(text);
            }
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
        true
    }

    /// The document to draw the stage from while a drag is held, with a stamp that tells one held
    /// state from another; `None` when nothing is held or the drag changes nothing.
    pub(in crate::workspace) fn width_preview(&mut self) -> Option<(u64, Arc<Document>)> {
        let (from, to) = self.springs.width.drag.filter(|(a, b)| a != b)?;
        let key = PreviewKey::Width {
            context: self.context_serial,
            revision: self.active().revision(),
            frame: self.frame,
            from,
            to,
        };
        if let Some(kept) = self
            .springs
            .width
            .preview
            .as_ref()
            .and_then(|p| p.matching(&key))
        {
            return Some(kept);
        }
        let document = self.width_drag_document(from, to);
        let stamp = self.drag_preview.next_stamp();
        self.springs.width.preview = document.map(|document| HeldPreview {
            key,
            stamp,
            document,
        });
        self.springs
            .width
            .preview
            .as_ref()
            .map(|p| (p.stamp, Arc::clone(&p.document)))
    }

    /// The document a drag from `from` to `to` would leave, if it would change anything.
    fn width_drag_document(&self, from: Pos2, to: Pos2) -> Option<Arc<Document>> {
        let (target, grab) = self.width_grab_at(from)?;
        let (commands, _) = self
            .width_commands(target, grab, stage(to), self.springs.width.one_side)
            .ok()?;
        flare_commands::apply_all(self.document(), commands)
            .ok()
            .flatten()
            .map(Arc::new)
    }

    /// The Width tool's options: the built-in profiles, applied to the stroke selected (or the one
    /// the tool works on), and what the tool does.
    pub(in crate::workspace) fn width_options(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for preset in ProfilePreset::ALL {
                if ui.button(preset_label(self, preset)).clicked() {
                    chosen = Some(preset);
                }
            }
        });
        if let Some(preset) = chosen {
            self.apply_width_preset(preset);
        }
        ui.label(
            egui::RichText::new(tr!(self, "width-opt-hint")).color(flare_ui::theme::text_dim()),
        );
        self.width_saved_options(ui);
    }

    /// Gives every stroked shape selected (or the one the tool works on) the preset, as one step.
    pub(in crate::workspace) fn apply_width_preset(&mut self, preset: ProfilePreset) {
        let Some(scene) = self.scene_id() else { return };
        let mut targets = self.stroked_selection();
        if targets.is_empty() {
            targets.extend(self.width_target());
        }
        match width::set_preset(self.document(), scene, &targets, preset) {
            Ok(commands) => self.run_batch(commands, "set the width profile"),
            Err(error) => {
                let text = refusal(self, &error);
                self.report(text);
            }
        }
    }
}
