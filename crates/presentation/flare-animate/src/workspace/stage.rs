//! The stage panel.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use flare_input::InputSample;

use super::*;

impl Workspace {
    pub(super) fn stage(&mut self, ui: &mut egui::Ui) {
        self.document_tabs(ui);
        self.stage_bar(ui);
        let available = ui.available_size();
        let (response, painter) = ui.allocate_painter(available, Sense::click_and_drag());
        painter.rect_filled(response.rect, 0.0, flare_ui::theme::stage_surround());
        let extent = self.stage_extent();
        self.stage_panel = response.rect;
        // A press on the stage takes the keyboard back from a field left focused in a panel, so
        // tool keys and shortcuts work again at once (a drag alone would not make egui let go).
        // The Text tool keeps it: its own field is being typed in.
        if response.is_pointer_button_down_on() && self.tool != Tool::Text {
            release_keyboard(ui.ctx());
        }
        self.stage_navigate(ui, &response, extent);
        // The stage is painted upright and turned afterwards, all of it at once; the rulers and
        // the pointer stay as the screen has them.
        let layer = painter.layer_id();
        let turned_from = flare_ui::view::turn::painted_so_far(ui.ctx(), layer);
        // The Space bar lends the Hand for this pass; the picked tool comes back after it.
        let picked = self.lend_space_hand();
        let chosen_before = self.selection_all();
        self.stage_body(ui, &response, &painter, extent);
        if self.selection_all() != chosen_before {
            self.timeline_follows_selection();
        }
        self.warp_content_paint(ui.ctx(), layer);
        flare_ui::view::turn::turn_painted(
            ui.ctx(),
            layer,
            turned_from,
            response.rect.center(),
            self.stage_view.rotation(),
        );
        if self.display.show_rulers {
            let scale = self.stage_view.scale(response.rect, extent);
            let image_rect = self.stage_view.image_rect(response.rect, extent);
            self.stage_rulers(&painter, response.rect, image_rect, scale);
        }
        self.rotation_dial(ui, &response);
        self.transform_pointer(ui, &response);
        self.update_reshape_mark(response.hover_pos().and(self.pointer_stage));
        self.tool_pointer(ui, &response);
        if let Some(tool) = picked {
            self.tool = tool;
        }
        self.stage_media_drop(&response);
    }

    /// Everything on the stage that turns with it: the picture, the furniture over it, and what
    /// the tools do and draw. Points come in from the screen through the view, so a tool never
    /// sees the turn.
    fn stage_body(
        &mut self,
        ui: &mut egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        extent: Vec2,
    ) {
        let response = response.clone();
        // The stage, and what is being edited on it: the same, except for a symbol edited in
        // place, whose own units are placed where its instance is. The stage's color, border,
        // grid and guides belong to the stage; the picture, the tools and what they draw to
        // what is edited.
        let stage_scale = self.stage_view.scale(response.rect, extent);
        self.display.stage_zoom = stage_scale;
        let stage_rect = self.stage_view.image_rect(response.rect, extent);
        let scale = self.content_scale(stage_scale);
        let image_rect =
            Rect::from_min_size(self.content_origin(stage_rect, stage_scale), extent * scale);
        let bg = self.document().stage().background().to_array();
        painter.rect_filled(
            stage_rect,
            0.0,
            Color32::from_rgba_unmultiplied(bg[0], bg[1], bg[2], bg[3]),
        );
        let reach = self.stage_view.upright_reach(response.rect);
        // Under the artwork, the grid shows over the stage's background but below every drawing,
        // as tracing paper does; over it, it is a measuring overlay.
        if self.display.show_grid && !self.display.grid_over_artwork {
            self.stage_grid(painter, reach, stage_rect, extent, stage_scale);
        }
        let texture_from = flare_ui::view::turn::painted_so_far(ui.ctx(), painter.layer_id());
        if let Some(texture) = &self.texture {
            // Until the texture catches up with a zoom or pan it is drawn where it belongs, never
            // stretched over the stage; the stage color shows through the rest.
            let region = texture.view.region;
            let shown = Rect::from_min_max(
                image_rect.min + region.min.to_vec2() * scale,
                image_rect.min + region.max.to_vec2() * scale,
            );
            painter.image(
                texture.handle.id(),
                shown,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            if let Some(wanted) =
                self.desired_texture_view(ui.ctx().pixels_per_point(), texture_side_limit(ui.ctx()))
                && wanted != texture.view
            {
                self.paint_exposed(painter, texture, wanted.region, image_rect.min, scale);
                ui.ctx().request_repaint();
            }
        } else {
            painter.text(
                stage_rect.center(),
                Align2::CENTER_CENTER,
                "Nothing to show",
                FontId::proportional(16.0),
                Color32::GRAY,
            );
        }
        let texture_to = flare_ui::view::turn::painted_so_far(ui.ctx(), painter.layer_id());
        painter.rect_stroke(
            stage_rect,
            0.0,
            Stroke::new(1.0, Color32::DARK_GRAY),
            StrokeKind::Outside,
        );

        if self.display.show_grid && self.display.grid_over_artwork {
            self.stage_grid(painter, reach, stage_rect, extent, stage_scale);
        }
        self.stage_guides(ui, response.rect, stage_rect, stage_scale);
        // The symbol edited in place, and what the tools draw over it, take the instance's shape.
        let texture = (texture_from, texture_to);
        self.mark_content_paint(ui.ctx(), painter.layer_id(), texture, image_rect.min);
        self.assist_overlay(painter, reach, image_rect, scale);
        self.rig_overlay(painter, image_rect, scale);
        self.text_editor(ui.ctx(), image_rect, scale);
        self.handle_radius = 8.0 / scale.max(f32::EPSILON);
        self.uniform_scale = ui.input(|i| i.modifiers.shift);
        self.skew_modifier = ui.input(|i| i.modifiers.alt);
        // Tools that place points snap them to the grid; tools that find things do not, or a
        // thin shape could not be clicked.
        let places = tool_places_points(self.tool);
        let snap = self
            .display
            .snap_to_grid
            .then_some((self.display.grid_size, self.display.grid_reach))
            .filter(|_| places);
        let guides = if self.display.show_guides && places {
            self.display.guides.clone()
        } else {
            Vec::new()
        };
        // Guides pull points to them whether or not the grid does.
        let (view, panel) = (self.stage_view, response.rect);
        // The grid and the guides are the stage's, so a point snaps on the stage and is then
        // taken into what is edited.
        let place = self.in_place().map(in_place::InPlace::stage_to_symbol);
        let to_doc = |p: Pos2| {
            let at = screen_to_stage(&view, panel, extent, p);
            let reach = 6.0 / stage_scale.max(f32::EPSILON);
            let at = guides::snap_for_drawing(at, snap, &guides, reach, stage_scale);
            in_place::content_point(place, at)
        };
        self.pointer_stage = response.hover_pos().map(to_doc);
        // A symbol dragged out of the Library and let go here goes where it was let go.
        if let Some(held) = response.dnd_release_payload::<super::panels::library::SymbolDrag>()
            && let Some(at) = response.ctx.pointer_latest_pos()
        {
            self.place_symbol_at(held.0, to_doc(at));
        }
        let to_screen = |p: Pos2| image_rect.min + p.to_vec2() * scale;
        // A second button tapped while a gesture is held is not a request for the menu. From a
        // pen it is the side button, which flips to the Eraser and back. It flips on the press:
        // a hand holding a pen moves it while pressing, so the press rarely ends as a click.
        if self.drag.is_none() && self.anchor_drag.is_none() && self.pen_in_use() {
            let pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
            if pressed && response.contains_pointer() {
                self.pen_button();
            }
        } else if self.drag.is_none() && self.anchor_drag.is_none() {
            if response.secondary_clicked()
                && let Some(p) = response.interact_pointer_pos()
            {
                self.springs.hints.picked = self.shape_hint_dot_at(to_doc(p));
                self.pick_for_stage_menu(to_doc(p));
            }
            response.context_menu(|ui| self.stage_menu(ui));
        }
        if self.camera_stage(&response, painter, scale, &to_screen)
            || self.bone_stage(&response, painter, &to_screen, &to_doc)
            || self.guide_stage(ui, &response, to_doc, scale)
        {
            return;
        }
        if self.tool == Tool::Text
            && response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.text_click(to_doc(p));
        }
        self.rotate_view_stage(ui, &response);
        self.hand_stage(&response);
        if matches!(self.tool, Tool::Ruler | Tool::Mirror) {
            let primary = egui::PointerButton::Primary;
            let origin = ui.input(|i| i.pointer.press_origin());
            if let Some(p) = response.interact_pointer_pos()
                && (response.dragged_by(primary) || response.clicked())
            {
                self.assist_drag(origin.map_or_else(|| to_doc(p), to_doc), to_doc(p));
            }
        }
        if matches!(
            self.tool,
            Tool::Pencil | Tool::PaintBrush | Tool::Brush | Tool::Blur | Tool::Smudge
        ) || self.eraser_rubs()
            || self.vector_encloses()
            || self.blend_kind().is_some()
        {
            let primary = egui::PointerButton::Primary;
            self.paint.straight_held = ui.input(|i| i.modifiers.shift);
            if let Some(p) = response.interact_pointer_pos()
                && response.dragged_by(primary)
            {
                let at = to_doc(p);
                // A pen reports how hard it presses; a mouse does not, and counts as full.
                let touch = ui.input(|i| {
                    i.events.iter().rev().find_map(|e| match e {
                        egui::Event::Touch {
                            force: Some(force), ..
                        } => Some(*force),
                        _ => None,
                    })
                });
                let (pressure, kind) = self.pointer_reading(touch);
                // The stroke starts where the button went down, not where the drag was noticed.
                let origin = ui
                    .input(|i| i.pointer.press_origin())
                    .filter(|_| self.freehand.is_empty())
                    .map(to_doc);
                for at in origin.into_iter().chain([at]) {
                    if let Some(sample) =
                        InputSample::new(f64::from(at.x), f64::from(at.y), pressure, kind)
                            .and_then(|s| self.steady_freehand(s, scale))
                    {
                        self.lay_freehand(sample, scale);
                    }
                }
                if self.tick_freehand(ui.input(|i| i.unstable_dt), scale) {
                    ui.ctx().request_repaint();
                }
            }
            if response.drag_stopped_by(primary) {
                self.finish_freehand(scale);
                // The overlay above has already been drawn this frame, so the stroke that was just
                // committed would be missing until the next one: a blink on release.
                self.draw_settling(painter, to_screen, scale);
            }
            if self.freehand.len() > 1 {
                let strokes = self.freehand_preview(scale);
                let pixel = 1.0 / painter.pixels_per_point();
                painter.add(egui::Shape::mesh(stroke_preview::mesh(
                    &strokes, to_screen, pixel,
                )));
            }
            self.draw_vector_area(painter, to_screen);
        }
        if self.tool == Tool::Lasso {
            let primary = egui::PointerButton::Primary;
            if let Some(p) = response.interact_pointer_pos()
                && response.dragged_by(primary)
            {
                flare_tools::lasso::freehand::extend(&mut self.lasso, to_doc(p), scale);
            }
            if response.drag_stopped_by(primary) {
                self.finish_lasso(ui.input(|i| i.modifiers.shift));
            }
            if self.lasso.len() > 1 {
                let mut points: Vec<Pos2> = self.lasso.iter().map(|p| to_screen(*p)).collect();
                points.push(points[0]);
                painter.add(egui::Shape::line(
                    points,
                    Stroke::new(1.5, flare_ui::theme::accent()),
                ));
            }
        }
        self.draw_marquee(painter, &to_screen);
        self.corner_tools(ui, &response, scale, to_doc, to_screen, painter);
        if self.tool == Tool::MagicWand {
            if response.clicked()
                && let Some(p) = response.interact_pointer_pos()
            {
                let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
                self.wand_click(to_doc(p), shift, alt);
            }
            self.draw_wand(painter, to_screen);
        }
        self.zoom_click(ui, &response, extent);
        if tool_acts_on_press(self.tool) {
            self.paint_tool_press(ui, &response, &to_doc);
        } else if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            let shift = ui.input(|i| i.modifiers.shift);
            self.click_with_tool(to_doc(p), shift);
            self.anchor_click(to_doc(p));
        }
        if self.tool == Tool::Pen {
            // A press that turns into a drag starts where the button went down, not where
            // egui noticed the drag; a plain click adds a corner point.
            let origin = ui.input(|i| i.pointer.press_origin());
            let here = response.interact_pointer_pos();
            if response.drag_started_by(egui::PointerButton::Primary)
                && let Some(p) = origin.or(here)
            {
                self.pen_press(to_doc(p));
            }
            if response.dragged_by(egui::PointerButton::Primary)
                && let Some(p) = here
            {
                self.pen_drag(to_doc(p));
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                self.pen_release();
            }
            if response.double_clicked() {
                self.pen_finish();
            } else if response.clicked()
                && let Some(p) = here
            {
                self.pen_press(to_doc(p));
                self.pen_release();
            }
        }
        if response.clicked() || response.drag_started() {
            self.frame_focus.on_frames = false;
        }
        let additive = ui.input(|i| i.modifiers.shift);
        let primary = egui::PointerButton::Primary;
        // A drag begins where the button went down, not where the pointer is once it has moved
        // far enough to count as a drag: a small handle (Free Transform's squares and rotate
        // knobs) is left behind by then.
        if response.drag_started_by(primary)
            && let Some(p) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
        {
            self.begin_drag_with(to_doc(p), additive);
        }
        // egui ends a drag when any button comes up, so a second button pressed and let go
        // mid-gesture (a two-finger tap on a trackpad) would strand the gesture: frozen where
        // it was, and never committed. A held gesture follows the primary button instead.
        let (primary_down, primary_up, pointer) = ui.input(|i| {
            let p = &i.pointer;
            (p.primary_down(), p.primary_released(), p.interact_pos())
        });
        let held = self.drag.is_some()
            || self.gradient_transform_held()
            || self.anchor_drag.is_some()
            || self.magnet_held()
            || self.asset_warp_held()
            || self.width_held()
            || self.gradient_transform_held()
            || self.edge_bend_held()
            || self.warp_held()
            || self.bend_held()
            || self.primitive_held();
        if (response.dragged_by(primary) || (held && primary_down))
            && let Some(p) = response.interact_pointer_pos().or(pointer)
        {
            self.update_drag(to_doc(p));
            // The stage picture for where the pointer is now is asked for on the next pass,
            // which must come even if the pointer stops here.
            if self.drag.is_some_and(|d| d.mode != DragMode::Draw)
                || self.magnet_held()
                || self.asset_warp_held()
                || self.width_held()
                || self.gradient_transform_held()
                || self.edge_bend_held()
                || self.anchor_drag.is_some()
                || self.warp_held()
                || self.bend_held()
                || self.primitive_held()
            {
                ui.ctx().request_repaint();
            }
        }
        if response.drag_stopped_by(primary) || (held && primary_up) {
            self.end_drag();
            // What a geometry tool just committed: this frame's overlay is already drawn, and
            // the drag preview is gone, so it would be missing until the next one.
            self.draw_settling(painter, to_screen, scale);
        }
        // A plain click with the select tool also selects (or clears the selection).
        if response.clicked()
            && matches!(
                self.tool,
                Tool::Select | Tool::Subselection | Tool::FreeTransform
            )
            && let Some(p) = response.interact_pointer_pos()
        {
            // With the Subselection tool a click on a point of the selected shape chooses that
            // point instead.
            if !(self.tool == Tool::Subselection && self.select_anchor_at(to_doc(p))) {
                self.selected_anchor = None;
                self.select_at(to_doc(p), additive);
                // A click on empty stage shows the document's settings.
                if !self.has_selection() {
                    self.show_props_context(PropsContext::Document);
                }
            }
        }

        // A plain click puts a deformer on the artwork too, not only a press that drags.
        if response.clicked()
            && matches!(self.tool, Tool::Warp | Tool::BendLine)
            && let Some(p) = response.interact_pointer_pos()
        {
            self.warp_click(to_doc(p));
        }

        // Double-click an instance to edit its symbol; double-click empty stage to go back.
        if response.double_clicked()
            && self.tool == Tool::Select
            && let Some(p) = response.interact_pointer_pos()
        {
            self.select_at(to_doc(p), false);
            if self.edit_selected_text() {
                // Text opens in its editor.
            } else if self.selected.is_some() {
                if let Some((instance, symbol)) = self.selected_instance() {
                    self.enter_instance_in_place(instance, symbol);
                } else {
                    self.select_connected();
                }
            } else {
                self.exit_symbol();
            }
        }

        self.stage_motion_guides(painter, to_screen);
        self.stage_mannequin(painter, &to_screen);
        self.draw_pen_path(painter, &to_screen);

        let outline = Stroke::new(1.5, Color32::from_rgb(40, 120, 255));
        // The boxes move as the artwork does, snapped to the grid if it is.
        let moving = match self.drag.and_then(|d| self.drag_edit(&d)) {
            Some(drag_preview::DragEdit::Move(delta)) => delta,
            _ => Vec2::ZERO,
        };
        // While text is typed the box around it is the editor's, not the stored text's. A lone
        // turned instance has its box along its own sides, turned with it, as in Animate.
        let turned = if self.text.edit.is_some() {
            None
        } else {
            self.turned_box()
        };
        if let Some(frame) = turned {
            let corners = frame.corners().map(|p| to_screen(p + moving));
            painter.add(egui::Shape::closed_line(corners.to_vec(), outline));
        }
        // Simple drawing shows dots on its ink; everything else its box.
        let look = if self.text.edit.is_some() || turned.is_some() {
            selection_look::SelectionLook::default()
        } else {
            self.selection_look(scale)
        };
        selection_look::paint_dots(painter, &look.dots, moving, to_screen);
        for bounds in look.boxes {
            let shown = bounds.translate(moving);
            let rect = Rect::from_min_max(to_screen(shown.min), to_screen(shown.max));
            painter.rect_stroke(rect, 0.0, outline, StrokeKind::Outside);
        }
        self.draw_align_lines(painter, to_screen);
        if matches!(
            self.tool,
            Tool::Subselection | Tool::AddAnchor | Tool::DeleteAnchor | Tool::ConvertAnchor
        ) {
            let ink = Stroke::new(1.5, crate::workspace::ANCHOR_INK);
            self.draw_anchor_points(painter, &to_screen);
            self.draw_curve_handles(painter, to_screen);
            // The handles being pulled out of a point: the one going on, and its mirror.
            if self.tool == Tool::ConvertAnchor
                && let Some(d) = self.anchor_drag
            {
                let (from, to) = (to_screen(d.from), to_screen(d.to));
                let mirror = from + (from - to);
                painter.line_segment([mirror, to], Stroke::new(1.0, crate::workspace::ANCHOR_INK));
                for end in [mirror, to] {
                    painter.circle(end, 3.5, Color32::WHITE, ink);
                }
            }
        }
        self.draw_transform_frame(painter, to_screen, outline, moving);
        self.draw_drag_preview(painter, to_screen, scale);
    }
}
