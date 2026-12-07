# Shader graphs

Flare has a bounded, typed CPU shader graph (`flare_core::ShaderGraph`) and an RGBA image
renderer (`flare_render::{render_shader, apply_shader}`). Graphs evaluate deterministically on
the CPU, including in the browser-compatible libraries. `apply_shader` runs one graph on every
source pixel; a graph reads the pixel with `SourceColor` and `Channel`, as well as normalized
pixel-center `UvX`/`UvY` coordinates and time in seconds.

The current interchange file is versioned JSON. `flare shader import PROJECT NAME GRAPH.json`
adds or replaces an asset by name, `flare shader export PROJECT NAME GRAPH.json` writes an asset
back to that format, `flare shader remove PROJECT NAME` takes one out, and `flare shader list PROJECT` lists saved assets.
`flare shader render PROJECT OUTPUT.png --shader NAME` renders a project frame through an ordered
stack of up to 16 named graphs (`--frame`, `--width`, `--height` and `--transparent` are available).
Each graph receives the preceding graph's output as its source color. MCP exposes the same graph
library through `list_shader_graphs`, `get_shader_graph` and `set_shader_graph`; `export_png` accepts
the optional `shaders` list. The JSON shape is:

```json
{
  "version": 1,
  "nodes": [
    { "op": "constant", "args": 0.0 },
    { "op": "constant", "args": 0.0 },
    { "op": "constant", "args": 0.0 },
    { "op": "constant", "args": 1.0 },
    { "op": "color", "args": [0, 1, 2, 3] }
  ],
  "output": 4
}
```

Node indices are zero-based. Edges must point to an earlier node, so cycles are impossible.
Supported operations are `constant`, `uv_x`, `uv_y`, `time`, `source_color`, `channel`,
`add`, `multiply`, `sin`, `fract`, `noise2_d` and `color`; every graph ends at a color node.
Channels and output colors are normalized to 0..1. Graphs are limited to 256 nodes, 64 named
assets per document, and 1 MiB per imported file. `.flare` schema version 5 stores shader graph
records; loading validates the graph again.

The CLI and MCP server can list, export and edit these portable graph assets, and both can render a
frame through a shader stack. This is the foundation, not full source-format compatibility. Effects
are not yet attached to timeline objects or automatically applied by regular project export, and
the desktop app and the browser have a Shaders panel (Window > Shaders) to make, import, export and remove graphs, with a picture of each, and a node editor for the one chosen (see Authoring below). OpenToonz
Shader Fx XML descriptors and GLSL programs are not executed. Unity `.shadergraph` files and
Blender `.blend` node graphs are not imported.

## Authoring

`flare_editor::shader_edit` edits a graph as a node graph, and the node editor, `flare shader` and
the MCP server all use it, so every batch is checked the same way and is one undo step
(`shader_library::edit_graph` makes one command from the whole batch). The edits are `add_node`
(an op, optional `inputs`, `value` and `channel`; an input not given reads a new constant 0, or the
source color where a color is read), `set_value`, `set_channel`, `connect` (input `slot` of `node`
reads `source`), `remove_node` (what read it reads a new constant instead; the output cannot be
removed), `set_output` (a node that gives a color) and `prune` (take out what does not lead to the
output). A batch is all or nothing and is refused when a connection would make a loop, when a number
is connected where a color is read or the other way round, when a node, slot, channel (0 to 3) or
number is not usable, or when the graph would pass 256 nodes.

A saved graph lists every node after what it reads, so a connection from a later node to an earlier
one is allowed while editing: the graph is put in order again (keeping the old order wherever it
still holds) and the nodes may take new numbers. The report of `flare shader edit` and
`edit_shader_graph` gives the new numbering (`map`, the number each old node has now, null for one
taken out) and where the added nodes landed (`added`).

- Command line: `flare shader new PROJECT NAME` (the picture passed through unchanged, to start
  from), `flare shader ops` (the kinds of node and what they read and give), `flare shader show
  PROJECT NAME` (the nodes) and `flare shader edit PROJECT NAME --edit '{"edit":"add_node",
  "op":"sin"}' ...` (or `--file` with a JSON list), at most 1024 edits at once.
- MCP server: `list_shader_ops`, `describe_shader_graph`, `create_shader_graph` and
  `edit_shader_graph` (a list of the same edit objects).
- Window > Shaders: New makes a graph (named Shader 1, Shader 2, ... or by the name you give
  programmatically), and the graph chosen is drawn under the list as boxes in columns (by how many
  nodes lie between a node and the start) with a wire for each input. Click a node to choose it;
  click an output (the right dot) and then an input (a left dot), or drag between them, to
  connect; right-click an input to cut it (it then reads a new constant 0 or the source color).
  Add node, Make output, Remove node and Remove unused act on the node chosen; a constant's number
  (committed when the drag or the field is let go) and a channel's channel are set under the
  canvas, and the picture at the right shows what the graph makes as you edit, including a number
  still being dragged. Each action is one undo step, a refusal says why in the status line and
  changes nothing.
