//! What Asset Warp and Bend Line draw over the stage, and their options in Properties.
//!
//! The grid or the line is drawn bent, as the artwork under it is, so what is seen is where the
//! artwork goes: a grid's rows and columns are its rest lines taken through the deformer, a bend
//! line is its rest line taken through it. Its points are handles, the one in hand drawn where
//! the drag has put it.

use egui::{Color32, Painter, Pos2, Shape, Stroke, Ui, vec2};
use flare_document::Deformer;
use flare_document::deform::{MAX_BEND_POINTS, MAX_GRID, MIN_BEND_POINTS, MIN_GRID};
use flare_ui::chrome;
use glamx::DVec2;

use crate::workspace::*;

/// How many steps each cell of a grid, or piece of a bend line, is drawn in.
const STEPS: usize = 12;

impl Workspace {
    /// The deformer being edited, over the stage, when Asset Warp or Bend Line is in hand.
    pub(in crate::workspace) fn draw_warp(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if !matches!(self.tool, Tool::Warp | Tool::BendLine) {
            return;
        }
        let Some((mut deformer, space)) = self.warp_shown() else {
            return;
        };
        let held = self.warp_dragged();
        if let Some((index, at)) = held
            && let Ok(moved) = deformer.moved(index, at)
        {
            deformer = moved;
        }
        let mapper = deformer.mapper();
        let screen = |p: DVec2| {
            let q = space.transform_point2(p);
            to_screen(Pos2::new(q.x as f32, q.y as f32))
        };
        let bent = |p: DVec2| screen(mapper.map(p));
        let ink = crate::workspace::ANCHOR_INK;
        let draw = |points: Vec<Pos2>| {
            painter.add(Shape::line(
                points.clone(),
                Stroke::new(3.0, Color32::from_black_alpha(140)),
            ));
            painter.add(Shape::line(points, Stroke::new(1.0, ink)));
        };
        match &deformer {
            Deformer::Grid(grid) => {
                let rest = grid.rest_points();
                let (columns, rows) = (grid.columns(), grid.rows());
                let along = |a: DVec2, b: DVec2| {
                    (0..=STEPS)
                        .map(|i| bent(a.lerp(b, i as f64 / STEPS as f64)))
                        .collect::<Vec<_>>()
                };
                for row in 0..rows {
                    let mut line = Vec::new();
                    for column in 0..columns - 1 {
                        let (a, b) = (
                            rest[row * columns + column],
                            rest[row * columns + column + 1],
                        );
                        line.extend(along(a, b));
                    }
                    draw(line);
                }
                for column in 0..columns {
                    let mut line = Vec::new();
                    for row in 0..rows - 1 {
                        let (a, b) = (
                            rest[row * columns + column],
                            rest[(row + 1) * columns + column],
                        );
                        line.extend(along(a, b));
                    }
                    draw(line);
                }
            }
            Deformer::Bend(bend) => {
                let line = bend
                    .rest()
                    .windows(2)
                    .flat_map(|pair| {
                        (0..=STEPS).map(move |i| pair[0].lerp(pair[1], i as f64 / STEPS as f64))
                    })
                    .map(bent)
                    .collect();
                draw(line);
            }
        }
        self.draw_bend_handles(painter, space, &to_screen);
        let round = matches!(deformer, Deformer::Bend(_));
        for (index, point) in deformer.points().iter().enumerate() {
            let at = screen(*point);
            let editing = round && self.springs.warp.vertex == Some(index);
            let fill = if held.is_some_and(|(i, _)| i == index) || editing {
                ink
            } else {
                Color32::WHITE
            };
            let edge = Stroke::new(1.0, Color32::BLACK);
            if round {
                painter.circle(at, 4.0, fill, edge);
            } else {
                let square = egui::Rect::from_center_size(at, vec2(7.0, 7.0));
                painter.rect(square, 0.0, fill, edge, egui::StrokeKind::Middle);
            }
        }
    }

    /// Asset Warp's and Bend Line's controls in Properties: what a new deformer goes on and how
    /// many points it has, and straightening or taking off the one being edited.
    pub(in crate::workspace) fn warp_options(&mut self, ui: &mut Ui) {
        chrome::row(ui, &tr!(self, "opt-warp-keyframe"), |ui| {
            ui.checkbox(&mut self.springs.warp.on_keyframe, "");
        });
        let grids = MIN_GRID..=MAX_GRID;
        if self.tool == Tool::Warp {
            let label = tr!(self, "opt-warp-columns");
            chrome::slider(
                ui,
                &label,
                &mut self.springs.warp.columns,
                grids.clone(),
                "",
                false,
            );
            let label = tr!(self, "opt-warp-rows");
            chrome::slider(ui, &label, &mut self.springs.warp.rows, grids, "", false);
        } else {
            let label = tr!(self, "opt-warp-points");
            let range = MIN_BEND_POINTS..=MAX_BEND_POINTS;
            chrome::slider(ui, &label, &mut self.springs.warp.points, range, "", false);
        }
        self.warp_preset_options(ui);
        if self.warp_shown().is_some() {
            ui.horizontal(|ui| {
                if ui.button(tr!(self, "opt-warp-reset")).clicked() {
                    self.warp_reset(false);
                }
                if ui.button(tr!(self, "opt-warp-remove")).clicked() {
                    self.warp_reset(true);
                }
            });
        }
        let help = if self.tool == Tool::Warp {
            "tools-help-warp"
        } else {
            "tools-help-bend-line"
        };
        ui.weak(self.tr(help));
    }
}
