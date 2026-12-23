//! The map of layer parents: a window that shows every layer that can follow or be followed as a
//! tree, each follower under the layer it follows with an arrow pointing up to it, and where the
//! links are made. Dragging a layer onto another makes it follow that one (`set_layer_parent`, one
//! undo step each), dropping it on "No parent" frees it, and the right-click menu offers the same
//! choices as the layer's own. A click on a name selects the layer and what it shows on the stage
//! at the playhead, so it is clear which drawing each name is. The tree is
//! `flare_tools::layer_link::hierarchy`.

use std::collections::HashMap;

use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use flare_core::LayerId;
use flare_tools::layer_link;
use flare_tools::ops;
use flare_ui::theme;

use super::*;

/// How far in a follower is set from the layer it follows.
const STEP: f32 = 22.0;
/// A name's box.
const NODE_HEIGHT: f32 = 22.0;
const NODE_WIDTH: f32 = 170.0;

/// The window's state; nothing here is saved.
#[derive(Debug, Default)]
pub(crate) struct ParentMap {
    pub(crate) open: bool,
}

/// A layer dragged in the map, to be dropped on the layer it is to follow.
#[derive(Clone, Copy, Debug)]
struct LayerDrag(LayerId);

impl Workspace {
    /// Opens the map, or shuts it when it is open.
    pub(in crate::workspace) fn toggle_parent_map(&mut self) {
        self.parent_map.open ^= true;
    }

    /// The map's window, while it is open.
    pub(in crate::workspace) fn parent_map_window(&mut self, ctx: &egui::Context) {
        if !self.parent_map.open {
            return;
        }
        let mut open = true;
        egui::Window::new(tr!(self, "timeline-parent-map"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(NODE_WIDTH + 4.0 * STEP)
            .show(ctx, |ui| self.parent_map_contents(ui));
        self.parent_map.open = open;
    }

    fn parent_map_contents(&mut self, ui: &mut Ui) {
        ui.weak(tr!(self, "parent-map-hint"));
        ui.add_space(4.0);
        let Some(scene) = self.scene_id() else {
            return;
        };
        let rows = layer_link::hierarchy(self.document(), scene);
        if rows.is_empty() {
            ui.weak(tr!(self, "parent-map-empty"));
            return;
        }
        // Dropped here, a layer follows nothing.
        let none = ui.add(
            egui::Button::new(tr!(self, "parent-map-none"))
                .min_size(vec2(NODE_WIDTH, NODE_HEIGHT))
                .sense(Sense::hover()),
        );
        if let Some(dropped) = none.dnd_release_payload::<LayerDrag>() {
            self.set_layer_parent(dropped.0, None);
        }
        drop_outline(ui, &none);
        ui.add_space(6.0);
        let mut boxes: HashMap<LayerId, Rect> = HashMap::new();
        let active = self.active_layer_id();
        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for row in &rows {
                    let name = self
                        .layer(row.layer)
                        .map(|l| l.name().to_owned())
                        .unwrap_or_default();
                    let response = ui
                        .horizontal(|ui| {
                            ui.add_space(row.depth as f32 * STEP);
                            let node = ui.add(
                                egui::Button::selectable(active == Some(row.layer), &name)
                                    .min_size(vec2(NODE_WIDTH, NODE_HEIGHT))
                                    .sense(Sense::click_and_drag()),
                            );
                            if let Some(parent) = row.parent.and_then(|p| self.layer(p)) {
                                ui.weak(tr!(
                                    self,
                                    "parent-map-follows",
                                    &[("name", parent.name())]
                                ));
                            }
                            node
                        })
                        .inner;
                    boxes.insert(row.layer, response.rect);
                    self.parent_map_node(ui, row.layer, &response);
                }
                draw_links(ui, &rows, &boxes);
            });
        // While a layer is dragged, a line from it to the pointer says where it is going.
        if let Some(dragged) = egui::DragAndDrop::payload::<LayerDrag>(ui.ctx())
            && let Some(from) = boxes.get(&dragged.0)
            && let Some(to) = ui.ctx().pointer_latest_pos()
        {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("parent map drag"),
            ));
            painter.line_segment([from.center(), to], Stroke::new(1.5, theme::accent()));
        }
    }

    /// What one name in the map does: a click selects it on the stage, a drag carries it to the
    /// layer it is to follow, a drop makes the dropped layer follow it, and the right-click menu
    /// picks its parent from a list.
    fn parent_map_node(&mut self, ui: &mut Ui, layer: LayerId, node: &egui::Response) {
        if node.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), LayerDrag(layer));
        }
        if let Some(dropped) = node.dnd_release_payload::<LayerDrag>() {
            if dropped.0 != layer {
                self.set_layer_parent(dropped.0, Some(layer));
            }
        } else if node.clicked() {
            self.select_layer_on_stage(layer);
        }
        drop_outline(ui, node);
        node.context_menu(|ui| {
            self.parent_menu(ui, layer);
        });
    }

    /// Makes `layer` the active layer and selects what it shows on the stage at the playhead,
    /// as a click on its name in the map does.
    pub(in crate::workspace) fn select_layer_on_stage(&mut self, layer: LayerId) {
        self.select_layer(layer);
        let Some(scene) = self.scene_id() else {
            return;
        };
        let shown: Vec<_> = ops::spans_at_frame(self.document(), scene, self.frame)
            .into_iter()
            .filter(|at| at.layer == layer)
            .collect();
        self.selected = shown.first().copied();
        self.also_selected = shown.into_iter().skip(1).collect();
    }
}

/// The accent ring around a place a dragged layer can be dropped, while it is over it.
fn drop_outline(ui: &Ui, response: &egui::Response) {
    if response.dnd_hover_payload::<LayerDrag>().is_some() {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            3.0,
            Stroke::new(1.5, theme::accent()),
            egui::StrokeKind::Outside,
        );
    }
}

/// The arrows of the tree: from each follower's left edge, along and up to the bottom of the box
/// of the layer it follows, pointing at it.
fn draw_links(ui: &Ui, rows: &[layer_link::LinkRow], boxes: &HashMap<LayerId, Rect>) {
    let painter = ui.painter();
    let ink = Stroke::new(1.2, theme::text_dim());
    for row in rows {
        let (Some(parent), Some(child)) = (
            row.parent.and_then(|p| boxes.get(&p)),
            boxes.get(&row.layer),
        ) else {
            continue;
        };
        let x = parent.left() + STEP * 0.5;
        let corner = pos2(x, child.center().y);
        painter.line_segment([pos2(child.left(), child.center().y), corner], ink);
        let tip = pos2(x, parent.bottom() + 1.0);
        painter.line_segment([corner, tip], ink);
        arrow_head(painter, tip, ink.color);
    }
}

/// A small head pointing up at `tip`.
fn arrow_head(painter: &egui::Painter, tip: Pos2, color: Color32) {
    let back = Vec2::new(4.0, 6.0);
    painter.add(egui::Shape::convex_polygon(
        vec![tip, tip + vec2(-back.x, back.y), tip + vec2(back.x, back.y)],
        color,
        Stroke::NONE,
    ));
}
