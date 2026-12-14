//! A bend line's points made corners, smooth points or cusps, with handles drawn on the stage
//! to drag, and the ready-made poses of both deformers (`flare_tools::deformer::presets`).

use egui::{Color32, Painter, Pos2, Stroke, Ui};
use flare_commands::Command;
use flare_document::{BendPreset, Deformer, GridPreset, VertexKind};
use flare_tools::deformer::{self, HandleSide, Preset};
use flare_ui::chrome;
use glamx::{DAffine2, DVec2};

use crate::workspace::*;

fn stage(p: Pos2) -> DVec2 {
    DVec2::new(f64::from(p.x), f64::from(p.y))
}

impl Workspace {
    /// The handles of the bend line point being edited, where they end, in the deformer's space:
    /// none for a point without handles.
    fn bend_handles(&self) -> Vec<(usize, HandleSide, DVec2)> {
        let (Some(index), Some((Deformer::Bend(bend), _))) =
            (self.springs.warp.vertex, self.warp_shown())
        else {
            return Vec::new();
        };
        let (Some(point), Some(vertex)) = (
            bend.points().get(index),
            bend.vertices().get(index).copied(),
        ) else {
            return Vec::new();
        };
        if !vertex.kind.has_handles() {
            return Vec::new();
        }
        let mut handles = Vec::new();
        if index > 0 {
            handles.push((index, HandleSide::In, *point + vertex.handle_in));
        }
        if index + 1 < bend.points().len() {
            handles.push((index, HandleSide::Out, *point + vertex.handle_out));
        }
        handles
    }

    /// The handle of the point being edited under `point` on the stage, if any.
    pub(in crate::workspace) fn bend_handle_at(&self, point: Pos2) -> Option<(usize, HandleSide)> {
        let (_, space) = self.warp_shown()?;
        let reach = f64::from(self.handle_radius) * 1.5;
        self.bend_handles()
            .into_iter()
            .map(|(i, side, at)| (i, side, space.transform_point2(at).distance(stage(point))))
            .filter(|(_, _, d)| *d <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, side, _)| (i, side))
    }

    /// The commands that put the handle in hand where the pointer is.
    pub(in crate::workspace) fn handle_commands(&self) -> Option<Vec<Command>> {
        let (index, side, at) = self.springs.warp.handle?;
        let (_, space) = self.warp_shown()?;
        if space.matrix2.determinant().abs() < 1e-12 {
            return None;
        }
        let to = space.inverse().transform_point2(stage(at));
        let (scene, target) = (self.scene_id()?, self.springs.warp.target?);
        deformer::move_handle(self.document(), scene, target, index, side, to).ok()?
    }

    /// The handles of the point being edited, over the stage: a line from the point to each and
    /// a small diamond at its end; the one in hand follows the pointer.
    pub(in crate::workspace) fn draw_bend_handles(
        &self,
        painter: &Painter,
        space: DAffine2,
        to_screen: &impl Fn(Pos2) -> Pos2,
    ) {
        let Some((Deformer::Bend(bend), _)) = self.warp_shown() else {
            return;
        };
        let screen = |p: DVec2| {
            let q = space.transform_point2(p);
            to_screen(Pos2::new(q.x as f32, q.y as f32))
        };
        let ink = crate::workspace::ANCHOR_INK;
        for (index, side, at) in self.bend_handles() {
            let end = match self.springs.warp.handle {
                Some((i, s, pointer)) if i == index && s == side => to_screen(pointer),
                _ => screen(at),
            };
            let from = screen(bend.points()[index]);
            painter.line_segment([from, end], Stroke::new(1.0, ink));
            let diamond = vec![
                end + egui::vec2(0.0, -4.0),
                end + egui::vec2(4.0, 0.0),
                end + egui::vec2(0.0, 4.0),
                end + egui::vec2(-4.0, 0.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                diamond,
                Color32::WHITE,
                Stroke::new(1.0, Color32::BLACK),
            ));
        }
    }

    /// Poses the deformer being edited as `preset` says, as one undo step.
    pub(in crate::workspace) fn warp_preset(&mut self, preset: Preset) {
        let (Some(scene), Some(target)) = (self.scene_id(), self.springs.warp.target) else {
            return;
        };
        match deformer::apply_preset(self.document(), scene, target, preset) {
            Ok(Some(commands)) => self.run_batch(commands, "pose the deformer"),
            Ok(None) => {}
            Err(error) => self.report(error.to_string()),
        }
    }

    /// Makes the bend line point being edited pass as `kind`, as one undo step.
    pub(in crate::workspace) fn warp_vertex_kind(&mut self, kind: VertexKind) {
        let (Some(scene), Some(target), Some(index)) = (
            self.scene_id(),
            self.springs.warp.target,
            self.springs.warp.vertex,
        ) else {
            return;
        };
        match deformer::set_vertex_kind(self.document(), scene, target, index, kind) {
            Ok(Some(commands)) => self.run_batch(commands, "change the bend line's point"),
            Ok(None) => {}
            Err(error) => self.report(error.to_string()),
        }
    }

    /// The ready-made poses, and for a bend line the kind of the point being edited, in the
    /// tool's options while a deformer is being edited.
    pub(in crate::workspace) fn warp_preset_options(&mut self, ui: &mut Ui) {
        let Some((deformer, _)) = self.warp_shown() else {
            return;
        };
        let icon = if matches!(deformer, Deformer::Grid(_)) {
            "tool-warp-grid"
        } else {
            "tool-bend-line"
        };
        chrome::section(ui, icon, &tr!(self, "opt-warp-presets"));
        let mut picked = None;
        ui.horizontal_wrapped(|ui| match deformer {
            Deformer::Grid(_) => {
                for (preset, key) in GridPreset::ALL.into_iter().zip([
                    "opt-warp-squash",
                    "opt-warp-stretch",
                    "opt-warp-lean-left",
                    "opt-warp-lean-right",
                    "opt-warp-bulge",
                    "opt-warp-pinch",
                ]) {
                    if ui.button(self.tr(key)).clicked() {
                        picked = Some(Preset::Grid(preset));
                    }
                }
            }
            Deformer::Bend(_) => {
                for (preset, label) in BendPreset::ALL.into_iter().zip([
                    self.tr("opt-bend-straight"),
                    "C".to_owned(),
                    self.tr("opt-bend-reversed-c"),
                    "S".to_owned(),
                    "Z".to_owned(),
                ]) {
                    if ui.button(label).clicked() {
                        picked = Some(Preset::Bend(preset));
                    }
                }
            }
        });
        if let Some(preset) = picked {
            self.warp_preset(preset);
        }
        let Deformer::Bend(bend) = deformer else {
            return;
        };
        let Some(vertex) = self
            .springs
            .warp
            .vertex
            .and_then(|i| bend.vertices().get(i).copied())
        else {
            ui.weak(tr!(self, "opt-bend-pick-point"));
            return;
        };
        let labels = [
            tr!(self, "opt-vertex-auto"),
            tr!(self, "opt-vertex-corner"),
            tr!(self, "opt-vertex-smooth"),
            tr!(self, "opt-vertex-cusp"),
        ];
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let current = VertexKind::ALL
            .iter()
            .position(|k| *k == vertex.kind)
            .unwrap_or(0);
        ui.label(tr!(self, "opt-bend-point"));
        if let Some(index) = chrome::segmented_some(ui, &labels, current, &[true; 4])
            && let Some(kind) = VertexKind::ALL.get(index)
            && *kind != vertex.kind
        {
            self.warp_vertex_kind(*kind);
        }
    }
}
