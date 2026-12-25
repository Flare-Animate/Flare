//! The options of a selected Rectangle or Oval Primitive in Properties: its size, and a
//! rectangle's corner radii or an oval's angles and hole, and whether an oval's part is closed.
//! A number is applied when it is let go, so a scrub is one undo step.

use egui::Ui;
use flare_document::{Primitive, Shape};
use flare_tools::ops::SpanRef;
use flare_tools::primitive::{self as prim, Change};
use flare_ui::{chrome, fields, number_field, theme};

use crate::workspace::*;

impl Workspace {
    /// The primitive's options, when `shape` is a live Rectangle or Oval Primitive.
    pub(in crate::workspace) fn primitive_section(
        &mut self,
        ui: &mut Ui,
        at: SpanRef,
        shape: &Shape,
    ) {
        let Some((primitive, _)) = shape.primitive_frame() else {
            return;
        };
        let icon = match primitive {
            Primitive::Rect { .. } => "tool-rectangle-primitive",
            Primitive::Oval { .. } => "tool-oval-primitive",
        };
        if !chrome::section(ui, icon, &tr!(self, "prop-primitive")) {
            return;
        }
        // The numbers in order: size, then the corner radii or the angles and hole (in per cent).
        let (labels, current): (Vec<&str>, Vec<f64>) = match primitive {
            Primitive::Rect { w, h, radii } => (
                vec![
                    "prop-primitive-width",
                    "prop-primitive-height",
                    "prop-primitive-corner-tl",
                    "prop-primitive-corner-tr",
                    "prop-primitive-corner-br",
                    "prop-primitive-corner-bl",
                ],
                vec![w, h, radii[0], radii[1], radii[2], radii[3]],
            ),
            Primitive::Oval {
                w,
                h,
                start,
                end,
                inner,
                ..
            } => (
                vec![
                    "prop-primitive-width",
                    "prop-primitive-height",
                    "prop-primitive-start",
                    "prop-primitive-end",
                    "prop-primitive-inner",
                ],
                vec![w, h, start, end, inner * 100.0],
            ),
        };
        // The values being scrubbed, when they are for this element.
        let mut values = match self.springs.primitive.fields.as_ref() {
            Some((scrubbed, values)) if *scrubbed == at => values.clone(),
            _ => current,
        };
        let mut changed = false;
        let mut done = false;
        for (i, key) in labels.iter().enumerate() {
            let label = self.tr(key);
            chrome::row(ui, &label, |ui| {
                let field = number_field(&mut values[i]).speed(0.5).max_decimals(1);
                let r = fields::quiet_number(ui, None, field);
                changed |= r.changed();
                done |= r.drag_stopped() || r.lost_focus();
            });
        }
        if changed {
            self.springs.primitive.fields = Some((at, values.clone()));
        }
        if done && let Some((_, values)) = self.springs.primitive.fields.take() {
            self.apply_primitive_fields(at, primitive, &values);
        }
        if let Primitive::Oval { closed, .. } = primitive {
            let mut closed_now = closed;
            let label = self.tr("prop-primitive-close");
            chrome::row(ui, &label, |ui| {
                if ui.checkbox(&mut closed_now, "").changed() {
                    self.apply_change_to(
                        at,
                        Change {
                            closed: Some(closed_now),
                            ..Change::default()
                        },
                    );
                }
            });
        }
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(self.tr("tools-help-primitive-handles"))
                .small()
                .color(theme::text_dim()),
        );
    }

    /// Applies the numbers a Properties scrub ended with, as one undo step.
    fn apply_primitive_fields(&mut self, at: SpanRef, primitive: Primitive, values: &[f64]) {
        let change = match primitive {
            Primitive::Rect { .. } => Change {
                w: Some(values[0]),
                h: Some(values[1]),
                radii: Some([values[2], values[3], values[4], values[5]]),
                ..Change::default()
            },
            Primitive::Oval { .. } => Change {
                w: Some(values[0]),
                h: Some(values[1]),
                start: Some(values[2]),
                end: Some(values[3]),
                inner: Some(values[4] / 100.0),
                ..Change::default()
            },
        };
        self.apply_change_to(at, change);
    }

    /// Makes `change` on the primitive at `at` as one undo step; a refusal is said in the status line.
    pub(in crate::workspace) fn apply_change_to(&mut self, at: SpanRef, change: Change) {
        let Some(scene) = self.scene_id() else {
            return;
        };
        match prim::apply(self.document(), scene, at, change) {
            Ok(commands) if commands.is_empty() => {}
            Ok(commands) => self.run_batch(commands, "primitive options"),
            Err(error) => self.report(error.to_string()),
        }
    }
}
