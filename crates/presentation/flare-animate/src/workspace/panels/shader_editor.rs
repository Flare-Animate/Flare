//! The node editor of the Shaders panel: the chosen graph drawn as boxes and wires, with a live
//! picture of what it makes. Every change goes through `flare_editor::shader_edit` (all or
//! nothing, loops and wrong types refused) and `flare_editor::shader_library` (one undo step), the
//! same `flare shader edit` and the MCP server's `edit_shader_graph` use.

use egui::{Ui, vec2};
use flare_core::{ShaderGraph, ShaderNode};
use flare_editor::shader_edit::{self, NodeKind, ShaderEdit, ValueKind, kind_of};
use flare_editor::shader_library;

use crate::workspace::Workspace;

/// The side of the live picture, in pixels.
const PREVIEW: u32 = 96;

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
                    let response = ui.add(flare_ui::number_field(&mut shown).speed(0.01));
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
