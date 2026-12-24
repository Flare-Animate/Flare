//! The Width tool's overlay: the width points of the stroke it works on, drawn over the stage (a
//! handle on either side of each point and a dot on the line, the chosen one filled), and the path
//! the widths are measured along.

use egui::{Color32, Painter, Pos2, Stroke};
use flare_document::sections_at;
use flare_tools::width::{self, WidthView};
use glamx::DVec2;

use crate::workspace::*;

use super::width::{Grab, MARK, MAX_SUBPATHS};

impl Workspace {
    /// The width points of the stroke the tool works on, drawn over the stage: each point is a
    /// handle on either side and a dot on the line, the chosen one filled.
    pub(in crate::workspace) fn draw_width(
        &self,
        painter: &Painter,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        if self.tool != Tool::Width {
            return;
        }
        let Some(scene) = self.scene_id() else { return };
        let target = self
            .springs
            .width
            .grab
            .map(|(at, _)| at)
            .or_else(|| self.width_target());
        let Some(view) = target.and_then(|at| width::view(self.document(), scene, at)) else {
            return;
        };
        self.draw_width_view(painter, &to_screen, &view, target);
    }

    fn draw_width_view(
        &self,
        painter: &Painter,
        to_screen: &impl Fn(Pos2) -> Pos2,
        view: &WidthView,
        target: Option<SpanRef>,
    ) {
        let line = Stroke::new(1.0, flare_ui::theme::accent());
        let to_px = |q: DVec2| to_screen(Pos2::new(q.x as f32, q.y as f32));
        let grabbed = self.springs.width.grab.and_then(|(_, g)| match g {
            Grab::Point { index, .. } => Some(index),
            Grab::Stroke { .. } => None,
        });
        // The path the widths are measured along, one polyline per subpath.
        for polyline in flare_document::flatten_outline(&view.path).unwrap_or_default() {
            let points: Vec<Pos2> = polyline.points.iter().map(|q| to_px(*q)).collect();
            painter.add(egui::Shape::line(
                points,
                Stroke::new(1.0, flare_ui::theme::accent().gamma_multiply(0.7)),
            ));
        }
        let Some(profile) = &view.profile else { return };
        for (index, p) in profile.points().iter().enumerate() {
            let chosen = target.is_some_and(|at| self.springs.width.selected == Some((at, index)))
                || grabbed == Some(index);
            let queries: Vec<(usize, f32)> = (0..MAX_SUBPATHS).map(|sub| (sub, p.t)).collect();
            for section in sections_at(&view.path, &queries)
                .into_iter()
                .take_while(Option::is_some)
                .flatten()
            {
                let (centre, normal) = section;
                let (c, left, right) = (
                    to_px(centre),
                    to_px(centre + normal * f64::from(p.left) * view.half),
                    to_px(centre - normal * f64::from(p.right) * view.half),
                );
                painter.line_segment([left, right], line);
                let fill = if chosen {
                    flare_ui::theme::accent()
                } else {
                    Color32::WHITE
                };
                diamond(painter, left, MARK, fill);
                diamond(painter, right, MARK, fill);
                painter.circle(c, MARK * 0.75, fill, line);
            }
        }
    }
}

fn diamond(painter: &Painter, c: Pos2, r: f32, fill: Color32) {
    let pts = vec![
        c + egui::vec2(0.0, -r),
        c + egui::vec2(r, 0.0),
        c + egui::vec2(0.0, r),
        c + egui::vec2(-r, 0.0),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        fill,
        Stroke::new(1.0, flare_ui::theme::accent()),
    ));
}
