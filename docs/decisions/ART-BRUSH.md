# Art and pattern brushes

Status: built. An art brush lays a library symbol's artwork along a drag, in two ways, as Animate's art
and pattern brushes do: **Art** (stretched) bends the artwork's shapes along the line, from its start to its
end and as thick across it as the brush's size; **Pattern** (repeated) places instances of the symbol along
the line, one every artwork-length times the spacing, each turned to the line and as large as the size.

AniCraft does not build art or pattern brushes (its ADR 0068 and parity table list them as not done), so the
design here is Flare's own. The line is the Paint Brush's centre line (`flare_tools::paint_brush::paint_line`), drawn from the pointer's
own samples with no steadying or ruler, as the Ink Paint Brush is, so the art follows the same hand.

## The model

- The brush is a choice, not a document field: a stroke is laid as ordinary content, so nothing is added to the
  file format. Stretched artwork is ordinary filled shapes; a pattern is ordinary symbol instances. Undo, the
  timeline and every export treat them as what they are.
- The artwork is the shapes in the first keyframe of each of the symbol's layers. Its bounds are the bounds of
  their points (control points included). A symbol with no shapes is refused ("no artwork"), and one with no
  width or no height is refused ("flat artwork").
- The size is the artwork's height across the line, in stage units (1 to 500). A pattern's instances are scaled
  by `size / height`, so the step between them is `width × scale × spacing`.
- The spacing is 0.05 to 10 artwork-lengths. A pattern drag places at most 2,000 instances; more is refused with
  the count.

## Geometry

- **Stretched.** Each artwork point at fraction `f` of the artwork's width is placed at arc length `f × L` along
  the line (`L` is the line's length), and offset along the line's normal by `(y − centre.y) × scale`. Curves are
  flattened to their straight pieces (`flare_document::flatten_outline`), and each edge is cut into pieces about
  four stage units long along the line, so the bend follows the line between the edge's ends (a rectangle's two
  long edges would otherwise run straight from one end of the line to the other). A drag's bent outlines are
  capped at 200,000 points. Each closed piece
  is closed; an open piece stays open. A shape keeps its solid colour; a gradient, a picture fill and the artwork's
  strokes are not carried, and that is the one place the result is less than the artwork.
- **Pattern.** Instances are placed at arc lengths `0, step, 2·step …` up to the line's end, each with the matrix
  `T(point) · R(tangent angle) · S(scale) · T(−centre)`, so the artwork's middle sits on the line and its x axis
  follows the line.
- A click (no movement) is skipped and listed, as the Paint Brush does. The whole drag, all strokes, is one
  batch and so one undo step.

## Surfaces

- Desktop and browser: the Paint Brush's options have Ink, Art and Pattern, the artwork (a combo of the library's
  symbols) and, for a pattern, the spacing. A drag lays the result on release. The stroke is not previewed as the
  artwork: the result appears when the pen lifts.
- Command line: `flare brush --art SYMBOL [--art-kind stretch|pattern] [--spacing N]`, with `--size` as the
  artwork's size. Not with `--paint-brush`.
- MCP: `brush_stroke` with `art`, `art_kind` and `spacing`.

## Tests

`crates/editing/flare-tools/src/art_brush/tests.rs` (the geometry and the refusals), the window's
`workspace/tests/art_brush.rs` (a drag in the window), `apps/flare-cli/tests/project/brush_stroke.rs` and
`apps/flare-mcp/tests/brush_stroke.rs`.
