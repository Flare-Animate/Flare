# Decision: Asset Warp

Status: the deformation is built and tested (`flare_tools::warp`: the rigid moving-least-squares
warp, its pin and point bounds, refusals for bad numbers). Not built yet: the document field and
its schema bump, the pin commands, the renderer and export, the tool (it stays a dimmed mock in the
tool strip, `tool-asset-warp`), the `flare warp` command line and the `warp_*` MCP tools, and the
bitmap mesh. Each is recorded in [SURFACES.md](../SURFACES.md).

## Why not yet

Animate's Asset Warp pins a shape or bitmap and drags the pins to bend it. A usable one needs three
things that do not exist yet: a document field that holds pins and their poses (and tweens them),
a renderer that draws a bitmap through a deformed mesh, and a path warp that keeps a shape's curves
smooth. None is a small change, and a stub that only moved points would not survive the first
undo, save or tween. It is better to settle the model here and build it in one go.

## Data model

- `Warp` (new, `flare-document`): `pins: Vec<Pin>` (at most 64), `grid: u8` (mesh cells along the
  longer side, 4 to 48, default 16). A `Pin` is `rest: DocumentPoint` (where it was placed, in the
  element's own coordinates, never changes) and `at: DocumentPoint` (where it is now).
- Carried by `Shape` and by `Instance` of a bitmap, as an `Option<Warp>`, so it follows the element
  through `merged`, copies and the project file (a new schema version, older readers refuse the
  newer file rather than lose pins).
- A pin's `at` is what a keyframe stores, so a tween between two keyframes with pins moves them,
  which is how Animate animates a warp.

## Algorithm

Moving least squares, rigid variant (Schaefer, McPhee and Warren 2006): for a point `v`, weights
`w_i = 1 / |v - rest_i|^2`, the weighted centroids of the rest and current pins, and the best
rotation plus translation; the result is `v`'s new place. Rigid keeps a shape from shearing and
needs no matrix inversion, only a 2x2 sum per point. It is written from the paper, not from
`original/`, which has no warp.

- Vector shapes: flatten each subpath into points at most `0.5` units apart (bounded to 20,000
  points a shape), warp every point, keep the result as polylines. Curves lose their control
  points: the warp is applied when the pins move, from the unwarped path kept on the shape, so
  nothing degrades with repeated edits.
- Bitmaps: a regular grid of `grid` x `grid` vertices over the picture, each warped; the renderer
  draws the quads as triangles with the picture sampled at the vertex's rest position.

## Bounds

At most 64 pins, a mesh of 48 x 48 vertices (2,304), 20,000 flattened points a shape. A drag
recomputes only the moved pin's influence on a worker (`PERFORMANCE.md`: nothing slow on the UI
thread) and previews at a coarser grid, committing the full grid on release as one undo step.
Pins are placed and moved by validated command batches (`AddPin`, `MovePin`, `RemovePin`); a batch
with a pin outside the element's bounds by more than its size, a non-finite point or a 65th pin
fails whole.

## Surfaces

- Desktop and browser: the Asset Warp tool places a pin on click, drags it, deletes one with
  Delete; pins show as dots over the element.
- `flare-cli`: `flare warp add-pin|move-pin|remove-pin FILE --at F --layer ID --element N --point X Y`.
- `flare-mcp`: `warp_add_pin`, `warp_move_pin`, `warp_remove_pin`.
- Rendering, SVG and PNG export draw the warp; SWF and XFL export write the warped outline as an
  ordinary shape and report it, since neither has the feature as Animate keeps it.

## The Eraser

The Eraser's trouble in a tool of this kind is that cutting merged shapes needs boolean geometry
on any path. Flare's Merge Drawing keeps shapes as closed contours, so the cut is a polygon
difference (`flare_tools::eraser`, with `i_overlay`); a warp has the same advantage, since it
works on the contours the element already has.
