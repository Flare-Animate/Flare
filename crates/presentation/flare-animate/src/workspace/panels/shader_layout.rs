//! Where the node editor puts each node of a shader graph: in columns by how many nodes lie
//! between it and the start of the graph, top to bottom in the graph's own order, so a graph is
//! read left to right and the layout needs nothing stored with the project. Pure, so it is
//! tested without a window.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use flare_core::ShaderGraph;
use flare_editor::shader_edit::inputs_of;

/// The width of a node, and the height of its title and of each input row, in points.
pub(crate) const NODE_WIDTH: f32 = 112.0;
pub(crate) const TITLE_HEIGHT: f32 = 20.0;
pub(crate) const ROW_HEIGHT: f32 = 18.0;
/// The space between columns and between nodes in a column.
const GAP: Vec2 = vec2(34.0, 10.0);
/// The margin round the whole graph.
const MARGIN: f32 = 8.0;

/// One node as laid out: its box, where each input plugs in and where its output comes out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NodeBox {
    pub rect: Rect,
    pub inputs: Vec<Pos2>,
    pub output: Pos2,
    /// The column: how many nodes the longest chain into it passes.
    pub depth: usize,
}

/// The boxes of every node of `graph`, in node order, and the size of the whole.
pub(crate) fn layout(graph: &ShaderGraph) -> (Vec<NodeBox>, Vec2) {
    let nodes = graph.nodes();
    let mut depth: Vec<usize> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let deeper = inputs_of(node)
            .into_iter()
            .filter_map(|i| depth.get(i).copied())
            .max()
            .map_or(0, |d| d + 1);
        depth.push(deeper);
    }
    let columns = depth.iter().copied().max().map_or(1, |d| d + 1);
    let mut filled = vec![MARGIN; columns];
    let mut boxes = Vec::with_capacity(nodes.len());
    let mut bottom = MARGIN;
    for (node, &column) in nodes.iter().zip(&depth) {
        let rows = inputs_of(node).len().max(1);
        let height = TITLE_HEIGHT + rows as f32 * ROW_HEIGHT;
        let min = pos2(
            MARGIN + column as f32 * (NODE_WIDTH + GAP.x),
            filled[column],
        );
        let rect = Rect::from_min_size(min, vec2(NODE_WIDTH, height));
        filled[column] += height + GAP.y;
        bottom = bottom.max(rect.max.y);
        let inputs = (0..inputs_of(node).len())
            .map(|slot| {
                pos2(
                    rect.min.x,
                    rect.min.y + TITLE_HEIGHT + (slot as f32 + 0.5) * ROW_HEIGHT,
                )
            })
            .collect();
        let output = pos2(rect.max.x, rect.min.y + TITLE_HEIGHT / 2.0);
        boxes.push(NodeBox {
            rect,
            inputs,
            output,
            depth: column,
        });
    }
    let width = MARGIN * 2.0 + columns as f32 * NODE_WIDTH + (columns as f32 - 1.0) * GAP.x;
    (boxes, vec2(width, bottom + MARGIN))
}
