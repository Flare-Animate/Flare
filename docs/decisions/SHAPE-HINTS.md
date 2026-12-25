# Shape hints

Status: built (schema 13). Adapted from AniCraft's shape hints (its ADR 0023), MIT OR Apache-2.0; see
[ATTRIBUTION.md](../../ATTRIBUTION.md).

## Why

A shape tween morphs one outline into another point for point, pairing outlines by size and starting
each closed outline at the best-fitting anchor. That is a good guess, not the artist's intent: a square
turned into a circle may spin as it morphs, and a letter into another letter often folds. Animate's
shape hints let the artist say which point of the first outline becomes which point of the second.

## What is stored

- A hint belongs to the keyframe that starts the shape tween: `FrameSpan::hints`, a list of
  `ShapeHint { start, end }`, both points in the layer's space (a shape's path is already there, since the
  importer bakes an element's transform into it). The letter is the position in the list, `a` first, at
  most 26 (`MAX_SHAPE_HINTS`). Removing one moves the later letters down.
- Nothing says whether a hint is placed. It is placed while its point lies on the outline of its shape,
  within 0.5 units (`HINT_TOLERANCE`), so an edit that moves the edge away unplaces it again with no stale
  flag to keep in step.
- Hints exist only on a shape tween. `FrameSpan::with_tween` drops them for any other tween, and `held()`
  drops them too, so a tween removed or replaced takes its hints with it. Splitting with F6 keeps them on
  both parts (their end points then may sit off the new end shape and show unplaced).
- The field is written only when there are hints (`skip_serializing_if`), and a file holding any is
  written at schema 13, which older builds refuse by name. A file without hints is unchanged, byte for
  byte, and opens in any build that reads its version.

## How the morph uses them

`flare_eval::morph_hinted` takes the hints that are placed on both outlines, each as the point on its
outline it snaps to, and falls back to the plain morph when none is (so a hint never breaks a tween, it
only steers one). Evaluation always takes this path; only baking in-betweens (`inbetween_content`) can take
`flare-tween`'s point sequence for a polyline stroke, and it does so only when nothing is hinted.

1. Each outline is cut at its hinted points (de Casteljau at the nearest parameter). The outlines a hint
   joins pair with each other: the first hint on an outline decides its partner, and the rest pair by
   size as before.
2. Closed outlines are turned to start at the first hint, so the pieces between consecutive hints
   correspond in order. Hints that cross the order of the others are dropped: on a loop the first hint
   anchors the order and the longest run after it is kept; on an open path, the longest increasing run.
3. Inside each pair of pieces, anchors correspond by how far along the piece they lie (by length), then
   both sides are subdivided to equal counts. Counting segments alone pairs a sliver with half an edge when
   a hint lands next to an anchor, and the in-between folds.

The contour representation is Flare's own (cubic pieces, `f64`); the hint steps are AniCraft's, redone on
it.

## Edits

`flare_tools::hints` turns a frame and a gesture into one command batch (`Command::SetShapeHints`, which
replaces the whole list of the span at `start` and is checked: a shape tween only, at most 26). The frame
names the tween the way the stage does: a frame inside a shape tween is its start side, and the frame the
tween ends on is its end side. Add puts a hint at the centre of both shapes, unplaced. Move snaps the point
to the nearest point of the outline on its keyframe, so a point dropped near an edge is placed. Remove and
clear are the same batch shape. A locked layer refuses. Each batch is one undo step.

The desktop app, `flare hint` and the `hint_*` MCP tools call these functions and nothing else.

## Surfaces

- Desktop and browser (one workspace): Modify > Shape > Add Shape Hint (Ctrl+Shift+H) and Remove All Hints;
  the stage's menu has Remove Hint on a dot under the pointer. The dots show on the tween's first frame
  (start points) and on the frame it ends on (end points), only under the selection tools. A dot is
  rose while it is not on an outline, amber once placed on the start, mint once placed on the end. A press
  that moves a dot drags it, and the drop is one undo step; a press that does not move changes nothing.
  The dot follows the pointer while it is held and is committed on release, not on every move (AniCraft
  commits each move; a release keeps one undo step without a stream of history entries).
- Export: SWF and the HTML5 page bake the in-betweens with the hints in place, so the hints shape them.
  XFL writes the shape tween without its hints and says so in the export report, since Flare does not yet
  write Animate's `morphHintsList`.
- Import: the `.anicraft` importer keeps a keyframe's hints when it starts a shape tween and holds one
  shape, and reports the rest.

## Not built

- Hints on text, and a View toggle to hide the dots. Hints inside a symbol edited in place use the same
  edits on its own timeline; that has not been tested.
- XFL import and export of Animate's `morphHintsList`: neither is read or written yet.
- Separate hints for a stroke's width and its fill (a hint steers the outline, which is what both follow).

## Measured

Release build, `morph_hinted` at t = 0.5, two circles of straight pieces with 26 hints each on the
start outline and placed on the end outline, one machine, 20 runs each:

| Pieces per outline | Plain morph | 26 hints |
|---|---|---|
| 20 | 3.7 µs | 0.19 ms |
| 200 | 0.18 ms | 0.48 ms |
| 1,000 | 0.03 ms | 1.95 ms |

The first version of the nearest-point search sampled every piece and took 17 ms at 1,000 pieces. Its
pieces are now skipped by the box test against the nearest piece end, which brought that to 1.95 ms.
Not yet done: each hint's nearest point is looked up about three times per evaluation (usable, the
pairing, and the cut); passing the places found once would cut that further. AniCraft's ADR reports
2.3 µs without hints and 119 µs with all 26 on a 20-segment star, on its own geometry, so the figures
are not directly comparable.
