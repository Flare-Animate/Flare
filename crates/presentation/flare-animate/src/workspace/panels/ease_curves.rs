//! The Edit Ease window's drawing: the preset gallery, the large curve with its handles and the
//! settings under it, and the moving ball.

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use flare_document::SpanInterp;
use flare_tween::{Easing, Interpolation, Params};
use flare_ui::theme;

use super::ease_editor::*;
use crate::workspace::Workspace;

impl Workspace {
    /// The presets, each drawn as its curve: a click puts it on the tween.
    pub(super) fn ease_gallery(
        &mut self,
        ui: &mut Ui,
        now: Ease,
        words: &Words,
        chosen: &mut Option<Option<SpanInterp>>,
    ) {
        let tops = [
            (words.classic.clone(), None, matches!(now, Ease::Classic(_))),
            (
                "Linear".to_owned(),
                preset(Interpolation::Linear, Easing::Auto, Params::default()),
                matches!(now, Ease::Preset(i) if i.interpolation() == Interpolation::Linear),
            ),
            (
                words.hold.clone(),
                preset(Interpolation::Constant, Easing::Auto, Params::default()),
                matches!(now, Ease::Preset(i) if i.interpolation() == Interpolation::Constant),
            ),
        ];
        ui.horizontal(|ui| {
            for (name, interp, on) in tops {
                let shown = interp.map_or(Ease::Classic(0), Ease::Preset);
                if tile(ui, &name, on, |t| shown.fraction(t)).clicked() {
                    *chosen = Some(interp);
                }
            }
        });
        ui.add_space(4.0);
        egui::Grid::new("ease-presets")
            .spacing(vec2(4.0, 4.0))
            .show(ui, |ui| {
                ui.label("");
                for easing in EASINGS {
                    ui.weak(easing_name(easing));
                }
                ui.end_row();
                for family in FAMILIES {
                    ui.label(family_name(family));
                    for easing in EASINGS {
                        let Some(interp) = preset(family, easing, Params::default()) else {
                            continue;
                        };
                        let on = matches!(now, Ease::Preset(i)
                            if i.interpolation() == family && easing_name(i.easing()) == easing_name(easing));
                        let name = format!("{} {}", family_name(family), easing_name(easing));
                        if tile(ui, &name, on, |t| interp.fraction(t)).clicked() {
                            // A family picked again keeps the overshoot or spring set for it.
                            let params = match now {
                                Ease::Preset(i) if i.interpolation() == family => i.params(),
                                _ => Params::default(),
                            };
                            *chosen = Some(preset(family, easing, params));
                        }
                    }
                    ui.end_row();
                }
            });
    }

    /// The large curve with its handles, the classic slider or the family's settings, and the
    /// moving ball.
    pub(super) fn ease_curve(
        &mut self,
        ui: &mut Ui,
        now: Ease,
        words: &Words,
        chosen: &mut Option<Option<SpanInterp>>,
        classic: &mut Option<i8>,
    ) {
        let held = self.ease_editor.drag;
        let shown = match (held, self.ease_editor.params, now) {
            (Some((_, handles)), _, _) => custom(handles).map_or(now, Ease::Custom),
            (None, Some(params), Ease::Preset(i)) => {
                preset(i.interpolation(), i.easing(), params).map_or(now, Ease::Preset)
            }
            _ => now,
        };
        let (response, painter) = ui.allocate_painter(Vec2::splat(GRAPH), Sense::drag());
        let rect = response.rect;
        painter.rect_filled(rect, 3.0, theme::field());
        let to = |t: f64, v: f64| {
            let up = ((v - LOW) / (HIGH - LOW)) as f32;
            pos2(
                rect.left() + 8.0 + (rect.width() - 16.0) * t as f32,
                rect.bottom() - rect.height() * up,
            )
        };
        let from = |p: Pos2| {
            let t = f64::from((p.x - rect.left() - 8.0) / (rect.width() - 16.0));
            let v = LOW + f64::from((rect.bottom() - p.y) / rect.height()) * (HIGH - LOW);
            (t, v)
        };
        // The 0 to 1 box: where the tween starts and ends.
        let dim = Stroke::new(1.0, theme::border());
        painter.line_segment([to(0.0, 0.0), to(1.0, 0.0)], dim);
        painter.line_segment([to(0.0, 1.0), to(1.0, 1.0)], dim);
        painter.line_segment([to(0.0, LOW), to(0.0, HIGH)], dim);
        painter.line_segment([to(1.0, LOW), to(1.0, HIGH)], dim);
        plot(
            &painter,
            Rect::from_min_max(to(0.0, HIGH), to(1.0, LOW)),
            (LOW, HIGH),
            Stroke::new(2.0, theme::accent()),
            |t| shown.fraction(t),
        );
        // The handles: a custom ease's own, or where one made from this ease would start.
        let handles = shown.handles();
        let ends = [to(0.0, 0.0), to(1.0, 1.0)];
        let grips = [
            to(handles[0], handles[1]),
            to(1.0 + handles[2], 1.0 + handles[3]),
        ];
        let strong = matches!(shown, Ease::Custom(_));
        let ink = if strong {
            theme::text()
        } else {
            theme::text_dim()
        };
        for (end, grip) in ends.into_iter().zip(grips) {
            painter.line_segment([end, grip], Stroke::new(1.0, ink));
            painter.circle(
                grip,
                4.5,
                if strong {
                    Color32::WHITE
                } else {
                    theme::panel()
                },
                Stroke::new(1.0, ink),
            );
        }
        // A drag of a handle makes a custom ease; the release puts it on the tween.
        if response.drag_started()
            && let Some(at) = response.interact_pointer_pos()
            && let Some(which) = (0..2)
                .filter(|&i| grips[i].distance(at) <= GRAB)
                .min_by(|&a, &b| grips[a].distance(at).total_cmp(&grips[b].distance(at)))
        {
            self.ease_editor.drag = Some((which, handles));
        }
        if let Some((which, mut working)) = self.ease_editor.drag
            && let Some(at) = response.interact_pointer_pos()
        {
            let (t, v) = from(at);
            let v = v.clamp(-1.0, 2.0);
            if which == 0 {
                working[0] = t.clamp(0.0, 1.0);
                working[1] = v;
            } else {
                working[2] = (t - 1.0).clamp(-1.0, 0.0);
                working[3] = v - 1.0;
            }
            self.ease_editor.drag = Some((which, working));
        }
        if response.drag_stopped()
            && let Some((_, working)) = self.ease_editor.drag.take()
        {
            *chosen = Some(custom(working));
        }
        // A ball that runs as the tween will, then rests at its end; off until Preview is ticked.
        ui.checkbox(&mut self.ease_editor.preview, &words.preview);
        if self.ease_editor.preview {
            let (track, painter) = ui.allocate_painter(vec2(GRAPH, 22.0), Sense::hover());
            let track = track.rect;
            painter.line_segment(
                [
                    pos2(track.left() + 8.0, track.center().y),
                    pos2(track.right() - 8.0, track.center().y),
                ],
                Stroke::new(1.0, theme::border()),
            );
            let clock = ui.input(|i| i.time) % (RUN + REST);
            let along = shown.fraction((clock / RUN).min(1.0)) as f32;
            let x = track.left() + 8.0 + (track.width() - 16.0) * along;
            painter.circle_filled(pos2(x, track.center().y), 6.0, theme::accent());
        }
        ui.weak(&words.drag_hint);
        ui.spacing_mut().slider_width = GRAPH - 90.0;
        // The classic slider, or Back's overshoot and Elastic's spring.
        match shown {
            Ease::Classic(ease) => {
                let mut value = ease;
                let range = -flare_document::MAX_EASE..=flare_document::MAX_EASE;
                let changed = ui
                    .horizontal(|ui| {
                        ui.label(&words.ease);
                        ui.add(egui::Slider::new(&mut value, range)).changed()
                    })
                    .inner;
                if changed {
                    *classic = Some(value);
                }
            }
            Ease::Preset(i)
                if matches!(
                    i.interpolation(),
                    Interpolation::Back | Interpolation::Elastic
                ) =>
            {
                let mut params = i.params();
                let mut done = false;
                let mut slide = |ui: &mut Ui,
                                 value: &mut f64,
                                 range: std::ops::RangeInclusive<f64>,
                                 name: &str| {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        let response = ui.add(egui::Slider::new(value, range).max_decimals(2));
                        done |=
                            response.drag_stopped() || (response.changed() && !response.dragged());
                        response.changed()
                    })
                    .inner
                };
                let changed = if i.interpolation() == Interpolation::Back {
                    slide(
                        ui,
                        &mut params.back_overshoot,
                        0.0..=flare_tween::MAX_BACK_OVERSHOOT,
                        &words.overshoot,
                    )
                } else {
                    let a = slide(
                        ui,
                        &mut params.elastic_amplitude,
                        1.0..=flare_tween::MAX_ELASTIC_AMPLITUDE,
                        &words.amplitude,
                    );
                    let b = slide(ui, &mut params.elastic_period, 0.05..=1.0, &words.period);
                    a || b
                };
                if changed {
                    self.ease_editor.params = Some(params);
                }
                if done {
                    self.ease_editor.params = None;
                    *chosen = Some(preset(i.interpolation(), i.easing(), params));
                }
            }
            _ => {}
        }
    }
}

/// Draws `f` from 0 to 1 in `rect`, `low` to `high` up the rectangle.
fn plot(
    painter: &egui::Painter,
    rect: Rect,
    (low, high): (f64, f64),
    stroke: Stroke,
    f: impl Fn(f64) -> f64,
) {
    let at = |t: f64, v: f64| {
        let up = ((v - low) / (high - low)).clamp(-0.05, 1.05) as f32;
        pos2(
            rect.left() + rect.width() * t as f32,
            rect.bottom() - rect.height() * up,
        )
    };
    let points = (0..=64)
        .map(|i| {
            let t = f64::from(i) / 64.0;
            at(t, f(t))
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
}

/// A preset tile: its curve in a small box, outlined when it is the tween's.
fn tile(ui: &mut Ui, name: &str, on: bool, f: impl Fn(f64) -> f64) -> egui::Response {
    let (response, painter) = ui.allocate_painter(Vec2::splat(TILE), Sense::click());
    let rect = response.rect;
    let fill = if response.hovered() {
        theme::panel_raised()
    } else {
        theme::field()
    };
    painter.rect_filled(rect, 3.0, fill);
    if on {
        painter.rect_stroke(
            rect,
            3.0,
            Stroke::new(1.5, theme::accent()),
            egui::StrokeKind::Inside,
        );
    }
    plot(
        &painter,
        rect.shrink(5.0),
        (-0.3, 1.3),
        Stroke::new(1.2, theme::text()),
        f,
    );
    response.on_hover_text(name)
}
