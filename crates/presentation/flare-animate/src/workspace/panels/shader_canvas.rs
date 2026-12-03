//! The canvas of the node editor: the boxes and wires of the chosen graph, and the clicks and
//! drags on their plugs.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, vec2};
use flare_core::{ShaderGraph, ShaderNode};
use flare_editor::shader_edit::{NodeKind, ValueKind, inputs_of, kind_of};
use flare_ui::theme;

use super::shader_editor::op_key;
use super::shader_layout::layout;
use crate::workspace::Workspace;

/// The height of the canvas, in points.
const CANVAS_HEIGHT: f32 = 260.0;
/// How close, in points, a pointer is to a plug to take it.
const PLUG: f32 = 7.0;
/// The side of the live picture, in pixels, so the canvas leaves room for it.
const PREVIEW: f32 = 96.0;

impl Workspace {
    /// The boxes and wires, and the clicks on them.
    pub(super) fn shader_canvas(&mut self, ui: &mut Ui, graph: &ShaderGraph) {
        let (boxes, size) = layout(graph);
        let reads: Vec<bool> = {
            let mut read = vec![false; graph.nodes().len()];
            read[graph.output()] = true;
            for node in graph.nodes() {
                for input in inputs_of(node) {
                    read[input] = true;
                }
            }
            read
        };
        let width = (ui.available_width() - PREVIEW - 24.0).max(160.0);
        let mut connect: Option<(usize, usize, usize)> = None;
        let mut cut: Option<(usize, usize)> = None;
        egui::ScrollArea::both()
            .id_salt("shader-canvas")
            .max_width(width)
            .max_height(CANVAS_HEIGHT)
            .show(ui, |ui| {
                let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                self.shaders.canvas = Some(area);
                let painter = ui.painter_at(area);
                let at = |p: egui::Pos2| area.min + p.to_vec2();
                painter.rect_filled(area, 4.0, theme::field());
                for (index, node) in graph.nodes().iter().enumerate() {
                    for (slot, source) in inputs_of(node).into_iter().enumerate() {
                        if let (Some(from), Some(to)) =
                            (boxes.get(source), boxes[index].inputs.get(slot))
                        {
                            wire(
                                &painter,
                                at(from.output),
                                at(*to),
                                wire_color(graph, source),
                            );
                        }
                    }
                }
                let pointer = ui.input(|i| i.pointer.interact_pos());
                let released = ui.input(|i| i.pointer.any_released());
                let mut dragging_from = None;
                for (index, node) in graph.nodes().iter().enumerate() {
                    let b = &boxes[index];
                    let rect = Rect::from_min_size(at(b.rect.min), b.rect.size());
                    let id = ui.scope_id().with(("shader-node", index));
                    let body = ui.interact(rect, id, Sense::click());
                    if body.clicked() {
                        self.shaders.node = Some(index);
                    }
                    self.paint_shader_node(
                        &painter,
                        node,
                        rect,
                        index,
                        graph.output() == index,
                        reads[index],
                    );
                    // The output plug: click it (or drag from it) to start a connection.
                    let out = at(b.output);
                    let plug = Rect::from_center_size(out, vec2(PLUG * 2.0, PLUG * 2.0));
                    let out_response = ui.interact(
                        plug,
                        ui.scope_id().with(("shader-out", index)),
                        Sense::click_and_drag(),
                    );
                    if out_response.clicked() {
                        self.shaders.pending =
                            (self.shaders.pending != Some(index)).then_some(index);
                    }
                    if out_response.drag_started() {
                        self.shaders.pending = Some(index);
                    }
                    if out_response.dragged() {
                        dragging_from = Some(out);
                    }
                    let lit = self.shaders.pending == Some(index);
                    painter.circle_filled(
                        out,
                        4.0,
                        if lit { theme::accent() } else { Color32::WHITE },
                    );
                    // The input plugs: a click takes the connection waiting, a right click cuts.
                    for (slot, plug_at) in b.inputs.iter().enumerate() {
                        let center = at(*plug_at);
                        let hit = Rect::from_center_size(center, vec2(PLUG * 2.0, PLUG * 2.0));
                        let response = ui.interact(
                            hit,
                            ui.scope_id().with(("shader-in", index, slot)),
                            Sense::click(),
                        );
                        if response.clicked()
                            && let Some(source) = self.shaders.pending.take()
                        {
                            connect = Some((index, slot, source));
                        }
                        if response.secondary_clicked() {
                            cut = Some((index, slot));
                        }
                        if released
                            && connect.is_none()
                            && dragging_from.is_none()
                            && let (Some(source), Some(p)) = (self.shaders.pending, pointer)
                            && p.distance(center) <= PLUG * 1.5
                        {
                            self.shaders.pending = None;
                            connect = Some((index, slot, source));
                        }
                        painter.circle_filled(center, 3.5, Color32::WHITE);
                    }
                }
                if let (Some(from), Some(p)) = (dragging_from, pointer) {
                    wire(&painter, from, p, theme::accent());
                }
            });
        if let Some((node, slot, source)) = connect {
            self.connect_shader_nodes(node, slot, source);
        } else if let Some((node, slot)) = cut {
            self.disconnect_shader_input(node, slot);
        }
    }

    fn paint_shader_node(
        &self,
        painter: &egui::Painter,
        node: &ShaderNode,
        rect: Rect,
        index: usize,
        output: bool,
        read: bool,
    ) {
        let chosen = self.shaders.node == Some(index);
        let kind = kind_of(node);
        painter.rect_filled(rect, 4.0, theme::panel());
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(
                if chosen { 2.0 } else { 1.0 },
                if chosen {
                    theme::accent()
                } else {
                    theme::text_dim()
                },
            ),
            egui::StrokeKind::Inside,
        );
        let title = Rect::from_min_size(
            rect.min,
            vec2(rect.width(), super::shader_layout::TITLE_HEIGHT),
        );
        let mut label = self.tr(&op_key(kind));
        match node {
            ShaderNode::Constant(v) => label = format!("{label} {v:.2}"),
            ShaderNode::Channel(_, c) => {
                label = format!("{label} {}", ["R", "G", "B", "A"][usize::from(*c).min(3)])
            }
            _ => {}
        }
        if output {
            label = format!("{label}  [{}]", self.tr("shaders-output-badge"));
        }
        let color = if read {
            Color32::WHITE
        } else {
            theme::text_dim()
        };
        painter.text(
            title.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            color,
        );
        for (slot, name) in input_names(kind).iter().enumerate() {
            let y = rect.min.y
                + super::shader_layout::TITLE_HEIGHT
                + (slot as f32 + 0.5) * super::shader_layout::ROW_HEIGHT;
            painter.text(
                egui::pos2(rect.min.x + 9.0, y),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(10.0),
                theme::text_dim(),
            );
        }
    }
}

/// What each input of a kind is called on the node.
fn input_names(kind: NodeKind) -> &'static [&'static str] {
    match kind {
        NodeKind::Channel => &["color"],
        NodeKind::Sin | NodeKind::Fract => &["x"],
        NodeKind::Add | NodeKind::Multiply => &["a", "b"],
        NodeKind::Noise2D => &["x", "y"],
        NodeKind::Color => &["r", "g", "b", "a"],
        _ => &[],
    }
}

fn wire_color(graph: &ShaderGraph, source: usize) -> Color32 {
    match graph.nodes().get(source).map(kind_of).map(NodeKind::output) {
        Some(ValueKind::Color) => Color32::from_rgb(240, 170, 60),
        _ => Color32::from_rgb(120, 190, 250),
    }
}

/// A curve from an output plug to an input plug.
fn wire(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, color: Color32) {
    let reach = ((to.x - from.x).abs() * 0.5).max(24.0);
    let shape = egui::epaint::CubicBezierShape::from_points_stroke(
        [from, from + vec2(reach, 0.0), to - vec2(reach, 0.0), to],
        false,
        Color32::TRANSPARENT,
        Stroke::new(1.5, color),
    );
    painter.add(shape);
}
