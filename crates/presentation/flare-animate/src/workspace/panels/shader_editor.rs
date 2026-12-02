//! The node editor of the Shaders panel: the chosen graph drawn as boxes and wires, with a live
//! picture of what it makes. Every change goes through `flare_editor::shader_edit` (all or
//! nothing, loops and wrong types refused) and `flare_editor::shader_library` (one undo step), the
//! same `flare shader edit` and the MCP server's `edit_shader_graph` use.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, vec2};
use flare_core::{ShaderGraph, ShaderNode};
use flare_editor::shader_edit::{self, NodeKind, ShaderEdit, ValueKind, inputs_of, kind_of};
use flare_editor::shader_library;
use flare_ui::theme;

use super::shader_layout::layout;
use crate::workspace::Workspace;

/// The side of the live picture, in pixels.
const PREVIEW: u32 = 96;
/// The height of the canvas, in points.
const CANVAS_HEIGHT: f32 = 260.0;
/// How close, in points, a pointer is to a plug to take it.
const PLUG: f32 = 7.0;

impl Workspace {
    /// The name of the graph the editor works on, and the graph.
    fn shader_in_hand(&self) -> Option<(String, ShaderGraph)> {
        let name = self.shaders.selected.clone()?;
        let asset = shader_library::find(self.document(), &name)?;
        Some((name, asset.graph().clone()))
    }

    /// Adds a new graph (the picture passed through unchanged) called `name`, or the first
    /// `Shader N` the project does not have when `name` is blank, as one undo step, and chooses
    /// it. Whether it was made; a refusal is reported.
    pub fn new_shader_graph(&mut self, name: &str) -> bool {
        let name = if name.trim().is_empty() {
            let taken = |n: &str| shader_library::find(self.document(), n).is_some();
            (1..)
                .map(|k| tr!(self, "shaders-default-name", &[("number", &k.to_string())]))
                .find(|n| !taken(n))
                .unwrap_or_default()
        } else {
            name.trim().to_owned()
        };
        let label = tr!(self, "hist-new-shader");
        let made = shader_library::create_graph(self.document(), &name)
            .map_err(|e| e.to_string())
            .and_then(|command| {
                self.active_mut()
                    .apply_labeled([command], &label)
                    .map_err(|e| e.to_string())
            });
        match made {
            Ok(()) => {
                self.shaders.selected = Some(name);
                self.shaders.node = None;
                self.shaders.pending = None;
                true
            }
            Err(error) => {
                self.shader_edit_failed(&name, &error);
                false
            }
        }
    }

    /// Says an edit of the graph `name` was refused.
    pub(crate) fn shader_edit_failed(&mut self, name: &str, error: &str) {
        let message = tr!(
            self,
            "shaders-cannot-edit",
            &[("name", name), ("error", error)]
        );
        self.report(message);
    }

    /// Makes `edits` to the chosen graph, all or none, as one undo step. The chosen node and the
    /// one waiting to be connected follow their nodes if the graph was put in order again.
    pub fn edit_shader(&mut self, edits: &[ShaderEdit]) -> bool {
        self.edit_shader_choosing(edits, true)
    }

    /// [`Workspace::edit_shader`]; the node the batch added is chosen when `choose_added`.
    fn edit_shader_choosing(&mut self, edits: &[ShaderEdit], choose_added: bool) -> bool {
        let Some(name) = self.shaders.selected.clone() else {
            return false;
        };
        let label = tr!(self, "hist-edit-shader");
        let outcome = shader_library::edit_graph(self.document(), &name, edits)
            .map_err(|e| e.to_string())
            .and_then(|(command, edited)| {
                self.active_mut()
                    .apply_labeled([command], &label)
                    .map(|()| edited)
                    .map_err(|e| e.to_string())
            });
        match outcome {
            Ok(edited) => {
                let follow =
                    |at: Option<usize>| at.and_then(|n| edited.map.get(n).copied().flatten());
                let added = edited.added.last().copied().filter(|_| choose_added);
                self.shaders.node = added.or(follow(self.shaders.node));
                self.shaders.pending = follow(self.shaders.pending);
                self.shaders.draft = None;
                true
            }
            Err(error) => {
                self.shader_edit_failed(&name, &error);
                false
            }
        }
    }

    /// Adds a node of `kind` to the chosen graph and chooses it.
    pub fn add_shader_node(&mut self, kind: NodeKind) -> bool {
        self.edit_shader(&[ShaderEdit::AddNode {
            op: kind,
            inputs: Vec::new(),
            value: None,
            channel: None,
        }])
    }

    /// Makes input `slot` of `node` read `source`. A loop or a number where a color goes is
    /// refused and said.
    pub fn connect_shader_nodes(&mut self, node: usize, slot: usize, source: usize) -> bool {
        self.edit_shader(&[ShaderEdit::Connect { node, slot, source }])
    }

    /// Cuts input `slot` of `node` from what it reads: it reads a new constant 0 (or the source
    /// color) instead.
    pub fn disconnect_shader_input(&mut self, node: usize, slot: usize) -> bool {
        let Some((_, graph)) = self.shader_in_hand() else {
            return false;
        };
        let Some(wants) = graph
            .nodes()
            .get(node)
            .and_then(|n| kind_of(n).inputs().get(slot).copied())
        else {
            return false;
        };
        let op = match wants {
            ValueKind::Float => NodeKind::Constant,
            ValueKind::Color => NodeKind::SourceColor,
        };
        // The node chosen stays chosen: the one added only stands in for what was cut.
        self.edit_shader_choosing(
            &[
                ShaderEdit::AddNode {
                    op,
                    inputs: Vec::new(),
                    value: None,
                    channel: None,
                },
                ShaderEdit::Connect {
                    node,
                    slot,
                    source: graph.nodes().len(),
                },
            ],
            false,
        )
    }

    /// Takes the chosen node out; what read it reads a new constant instead.
    pub fn remove_shader_node(&mut self, node: usize) -> bool {
        let done = self.edit_shader(&[ShaderEdit::RemoveNode { node }]);
        if done {
            self.shaders.node = None;
        }
        done
    }

    /// The picture of the chosen graph, with the constant being dragged in it when there is one:
    /// made again only when that changed.
    fn shader_preview(
        &mut self,
        ctx: &egui::Context,
        graph: &ShaderGraph,
    ) -> Option<egui::TextureHandle> {
        let shown = match self.shaders.draft {
            Some((node, value)) => {
                shader_edit::apply(graph, &[ShaderEdit::SetValue { node, value }])
                    .map(|e| e.graph)
                    .unwrap_or_else(|_| graph.clone())
            }
            None => graph.clone(),
        };
        if let Some((cached, texture)) = &self.shaders.preview
            && *cached == shown
        {
            return Some(texture.clone());
        }
        let image = flare_render::render_shader(&shown, PREVIEW, PREVIEW, 0.0).ok()?;
        let picture = egui::ColorImage::from_rgba_unmultiplied(
            [PREVIEW as usize, PREVIEW as usize],
            image.rgba(),
        );
        let texture = ctx.load_texture("shader-preview", picture, egui::TextureOptions::LINEAR);
        self.shaders.preview = Some((shown, texture.clone()));
        Some(texture)
    }

    /// The editor under the list of graphs, for the chosen graph.
    pub(crate) fn shader_editor(&mut self, ui: &mut Ui) {
        let Some((_, graph)) = self.shader_in_hand() else {
            return;
        };
        if self.shaders.node.is_some_and(|n| n >= graph.nodes().len()) {
            self.shaders.node = None;
        }
        ui.separator();
        ui.strong(tr!(self, "shaders-editor"));
        self.shader_toolbar(ui, &graph);
        ui.weak(tr!(self, "shaders-connect-hint"));
        ui.horizontal_top(|ui| {
            self.shader_canvas(ui, &graph);
            ui.vertical(|ui| {
                ui.label(tr!(self, "shaders-preview"));
                if let Some(texture) = self.shader_preview(&ui.ctx().clone(), &graph) {
                    ui.image((texture.id(), vec2(PREVIEW as f32, PREVIEW as f32)));
                }
            });
        });
        self.shader_node_settings(ui, &graph);
    }

    /// Add node, Make output, Remove node and Remove unused.
    fn shader_toolbar(&mut self, ui: &mut Ui, graph: &ShaderGraph) {
        let chosen = self.shaders.node;
        let mut add = None;
        let names: Vec<(NodeKind, String)> = NodeKind::ALL
            .into_iter()
            .map(|k| (k, self.tr(&op_key(k))))
            .collect();
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("shader-add-node")
                .selected_text(tr!(self, "shaders-add-node"))
                .show_ui(ui, |ui| {
                    for (kind, name) in &names {
                        if ui.selectable_label(false, name).clicked() {
                            add = Some(*kind);
                        }
                    }
                });
            let colored = chosen
                .and_then(|n| graph.nodes().get(n))
                .is_some_and(|n| kind_of(n).output() == ValueKind::Color);
            if ui
                .add_enabled(colored, egui::Button::new(tr!(self, "shaders-set-output")))
                .clicked()
                && let Some(node) = chosen
            {
                self.edit_shader(&[ShaderEdit::SetOutput { node }]);
            }
            let removable = chosen.is_some_and(|n| n != graph.output());
            if ui
                .add_enabled(
                    removable,
                    egui::Button::new(tr!(self, "shaders-remove-node")),
                )
                .clicked()
                && let Some(node) = chosen
            {
                self.remove_shader_node(node);
            }
            if ui.button(tr!(self, "shaders-prune")).clicked() {
                self.edit_shader(&[ShaderEdit::Prune]);
            }
        });
        if let Some(kind) = add {
            self.add_shader_node(kind);
        }
    }

    /// The boxes and wires, and the clicks on them.
    fn shader_canvas(&mut self, ui: &mut Ui, graph: &ShaderGraph) {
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
        let width = (ui.available_width() - PREVIEW as f32 - 24.0).max(160.0);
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

    /// The chosen node's number or channel, set as one undo step when the value is let go.
    fn shader_node_settings(&mut self, ui: &mut Ui, graph: &ShaderGraph) {
        let Some(node) = self.shaders.node else {
            ui.weak(tr!(self, "shaders-no-selection"));
            return;
        };
        match graph.nodes().get(node) {
            Some(ShaderNode::Constant(value)) => {
                let mut shown = self
                    .shaders
                    .draft
                    .filter(|(n, _)| *n == node)
                    .map_or(*value, |(_, v)| v);
                ui.horizontal(|ui| {
                    ui.label(tr!(self, "shaders-value"));
                    let response = ui.add(egui::DragValue::new(&mut shown).speed(0.01));
                    if response.changed() {
                        self.shaders.draft = Some((node, shown));
                    }
                    if response.drag_stopped() || response.lost_focus() {
                        let committed = self.shaders.draft.take();
                        if let Some((n, v)) = committed
                            && v.is_finite()
                            && v != *value
                        {
                            self.edit_shader(&[ShaderEdit::SetValue { node: n, value: v }]);
                        }
                    }
                });
            }
            Some(ShaderNode::Channel(_, channel)) => {
                let mut picked = None;
                ui.horizontal(|ui| {
                    ui.label(tr!(self, "shaders-channel"));
                    for (c, name) in ["R", "G", "B", "A"].into_iter().enumerate() {
                        if ui
                            .selectable_label(usize::from(*channel) == c, name)
                            .clicked()
                        {
                            picked = Some(c as u8);
                        }
                    }
                });
                if let Some(channel) = picked {
                    self.edit_shader(&[ShaderEdit::SetChannel { node, channel }]);
                }
            }
            _ => {}
        }
    }
}

/// The message key of a kind of node: `shaders-op-uv-x`.
pub(crate) fn op_key(kind: NodeKind) -> String {
    format!("shaders-op-{}", kind.name().replace('_', "-"))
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
