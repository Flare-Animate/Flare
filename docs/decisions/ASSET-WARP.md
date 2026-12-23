# Decision: Asset Warp

Status: built. A shape or a bitmap instance carries pins (`flare_document::Warp`), a project that holds
one is written at schema version 11 (older builds refuse it by name), the pins tween between keyframes,
the renderer draws a bent outline or a bent picture, SVG, SWF and XFL export write what they can and
report the rest, the Asset Warp tool is in the tool strip on desktop and browser (`flare-animate`), and
`flare warp add-pin|move-pin|remove-pin` and the `warp_add_pin`, `warp_move_pin`, `warp_remove_pin` MCP
tools make the same edits. What is not built is listed in [SURFACES.md](../SURFACES.md).

## Why a model first

Animate's Asset Warp pins a shape or bitmap and drags the pins to bend it. A usable one needs a document
field that holds pins and their poses (and tweens them), a renderer that draws a bitmap through a bent
mesh, and an outline that stays smooth. A stub that only moved points would not survive the first undo,
save or tween, so the model was settled first and built in one go.

## Data model

- `Warp` (`flare_document::warp`): `pins: Vec<WarpPin>` (at most 64) and `grid: u8` (mesh cells along the
  longer side, 4 to 48, default 16). A `WarpPin` is `rest` (where it was placed, in the element's own
  coordinates, never changed) and `at` (where it is now).
- Carried as `Option<Box<Warp>>` by `Shape` and by `BitmapInstance` (`Content::Bitmap`). An empty warp
  is stored as none, so a straight element is exactly as it was before warps existed.
- The element's own points are never changed. The warp is applied when the element is drawn, so an edit,
  an undo or a tween always starts from the artwork as it was drawn.
- A keyframe stores `at`, so a shape tween moves the pins: pins match by index, each `at` moves between its
  two places, the rests and the mesh stay those of the first keyframe. Warps that do not match hold the
  nearer keyframe's.
- Storage: `wire::warp` stores each pin as `[rest x, rest y, at x, at y]` and the grid. Files with a warp
  are written at `WARP_SCHEMA_VERSION` (11); files without one keep the version older builds read.

## Algorithm

Moving least squares, rigid variant (Schaefer, McPhee and Warren, 2006): for a point `v`, weights
`w_i = 1 / |v - rest_i|^2`, the weighted centroids of the rest and current pins, and the best rotation
plus translation. Rigid keeps a shape from shearing and needs no matrix inversion, only a 2 by 2 sum per
point. It is written from the paper; `original/` has no warp.

- Shapes: each subpath is flattened into points (a sample at most one unit apart on a curve, at most 256 a
  curve), every point warped, and the result drawn as polylines (`flare_document::warp_path`,
  `Shape::drawn_path`). An outline above 20,000 points is drawn unwarped and the export says so.
- Bitmaps: a regular mesh of the grid's vertices over the picture (`flare_document::mesh`). Each cell is
  the affine map through its three corners, and the cell is drawn half a pixel large so no seam shows.

## Edits

Pin edits are validated command batches built by `flare_tools::warp` (`add_pin`, `move_pin`,
`remove_pin`, and `drag_pin`, which places and moves a pin as one batch). They are built as the element's
span is replaced, as the Magnet's are, so they reuse the span commands and undo as one step. A batch is
refused whole when a pin lands further than one element's size outside the element, names a pin that is
not there, would be the 65th, or reaches an element that is neither a shape nor a bitmap (a symbol instance
is not warped).

## Bounds

At most 64 pins, a mesh of 48 by 48 cells (2,304), 20,000 flattened points a shape. Pins are placed and
dragged on the stage with the preview made from the same batch the release commits (`drag_preview`), so
what is let go is what was shown.

## Surfaces

- Desktop and browser: the Asset Warp tool, in its own cell of the tool strip. A click
  places a pin on the selected shape or bitmap, or on the bottom element of the layer drawn on; a drag
  from a pin moves it, a drag from elsewhere places one and moves it; Delete takes the chosen pin away.
  Pins show as dots over the element, the chosen one ringed.
- `flare-cli`: `flare warp add-pin|move-pin|remove-pin FILE --at FRAME [--layer ID] [--element N]`.
- `flare-mcp`: `warp_add_pin`, `warp_move_pin`, `warp_remove_pin`.
- Rendering and PNG export draw the warp. SVG export writes a bent outline as its warped points and a bent
  picture as one image with its mesh cells clipped. SWF and XFL export write the bent outline as an
  ordinary shape and say the pins were not kept; a bent picture is not written by those formats at all
  (XFL bitmaps are not built, SWF publishing does not write pictures).

## The Eraser

The Eraser's trouble in a tool of this kind is that cutting merged shapes needs boolean geometry
on any path. Flare's Merge Drawing keeps shapes as closed contours, so the cut is a polygon
difference (`flare_tools::eraser`, with `i_overlay`); a warp has the same advantage, since it
works on the contours the element already has.
