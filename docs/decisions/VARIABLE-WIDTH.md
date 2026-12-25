# Decision: variable-width strokes (the Width tool)

Status: built. A shape's stroke can carry a width profile (`flare_document::WidthProfile`). A project that
holds one is written at schema version 12 (`WIDTH_SCHEMA_VERSION`; older builds refuse it by name). The
Width tool is in the More tools list on desktop and browser, `flare width` and the `width_*` MCP tools make the same
edits, the profile tweens between keyframes, the renderer and SVG export draw it, and the `.anicraft` importer
reads it. What is not built is listed in [SURFACES.md](../SURFACES.md).

The design is adapted from AniCraft's variable-width strokes (its ADR 0018, `crates/doc/src/width.rs`,
`crates/engine/src/cmds_width.rs` and `src/widthtool.rs`, MIT OR Apache-2.0; see [ATTRIBUTION.md](../../ATTRIBUTION.md)).
The model, the interpolation, the built-in profiles and the tool's gestures follow it; the commands are Flare's
command batches and the storage is Flare's.

## Data model

- `WidthProfile` (`flare_document::width`): up to 64 `WidthPoint`s, each a position `t` along a subpath (0 at its
  start, 1 at its end, by arc length) and a half-width factor on the left and on the right. A factor is of the
  stroke's own nominal half-width, so changing the stroke's width scales the whole profile, as Animate does.
  Factors are at most 16. "Left" is the left of the direction of travel on the stage.
- Carried as `Option<Box<WidthProfile>>` by `Shape`, beside its stroke, not inside `Stroke`, which is `Copy`.
  A uniform profile is no profile, so a shape with no profile is drawn and stored exactly as before.
  `Shape::with_stroke` on a fresh shape has no profile, so a stroke a tool rebuilds draws at its nominal width.
- Between points the widths follow a monotone cubic (Fritsch–Carlson): they pass through every point, never
  overshoot one, and hold outside the first and last.
- Storage: each point is `[t, left, right]`, absent for a uniform stroke. Files with a profile are written at
  `WIDTH_SCHEMA_VERSION` (12). Files without one keep the version older builds read. A stored point that is not a
  number, or a profile over 64 points, is a damaged file.

## Outline

A variable stroke is drawn as the outline it makes (`flare_document::variable_outline`), filled in the stroke's
colour, not as a stroke. Each straight piece of a subpath becomes a trapezoid with its two ends' widths on each side,
and each sample point gets a half-disc per side at that side's width, so bends and ends are round (a butt end is
square). Every piece is wound the same way, so the non-zero fill of all of them is their union, with no offset curve
to self-intersect on the inside of a tight bend.

- Samples are 2 stage units apart along each subpath, at most 2,048 a subpath and 8,192 in all. A stroke that
  would need more is drawn at its nominal width, not dropped.
- Round joins and caps are used whatever join and cap the stroke names, except that a butt cap is kept. A dash
  style is not applied to a varying stroke, which is drawn solid.
- The pieces overlap, so the outline is for filling, not for measuring its area. Vector formats whose shapes are
  edges with a fill on each side (SWF, XFL) cannot take overlapping pieces, so they write the outline as one filled
  shape, the stroke's colour, when the shape has no fill of its own. A shape with its own fill keeps its nominal
  stroke there and the export reports it. The HTML5 page takes the same route.

## Tweens

Shape tweens blend profiles (`WidthProfile::lerp`). Profiles with the same number of points blend point by point,
exact at the keyframes; others blend the widths at every point of either. A uniform keyframe blends as all ones,
so a stroke can taper in over a tween.

## Edits

Every change is a command batch built by `flare_tools::width`: `set_profile` and `set_preset` (one batch for every
target), `edit_point` with `Add`, `Set` and `Remove` (the batch and the index of the point it leaves). Each batch
replaces the shape's element, is refused whole when any target is not a stroked shape or a value is out of range,
and is one undo step. `view`, `place` and `section` read a stroke for the tool and the command line. The tool
computes its gesture from the same batch its release commits, and its preview is that batch applied to a copy of the
document. The point limit is checked before a point is added.

## Picking and reach

A varying stroke is picked by its outline (the winding number of the drawn outline). Where a superset is enough (the
ink bounds, and the nearest-stroke test in hit testing) the reach is the nominal half-width times the widest factor.

## Measured

Measured with a timing test (not kept) in the dev profile, where `flare-document` is built at opt-level 2: a
tapered cubic about 300 units long builds its outline in a median of 0.089 ms (p90 0.104 ms), as 4,568 path
segments, over 200 runs; 300 such strokes in sequence take 27.6 ms. Not measured: how long the rasteriser takes to
fill those segments for a whole frame. The outline is rebuilt on every draw of a varying stroke, which is the
cost to watch if a drawing has thousands of them.

## Saved profiles

A profile the person names is kept in the **preferences**, not in a document: `Preferences.width_profiles`
in `preferences.json` beside the other settings (the browser keeps the same text in its own storage). Why
there and not in the document: a profile is the person's, and should be there for the next project, as the
brush shelf's presets are. The rules are `flare_tools::width::saved` (a name of 1 to 40 characters, at most
32 profiles, a profile stored as its points `[t, left, right]`, a saved profile re-checked when read, so an
edited file cannot put a profile Flare would not draw into the Width tool). The command line and MCP server
read and write the same file through `FLARE_CONFIG_DIR` or the platform's settings folder, keeping every
other setting in it. The desktop app keeps its own copy while it runs and writes it back at its next change,
so a profile saved from the command line shows in the window after the app restarts; the browser cannot see
the file at all, so its profiles are its own.

## Not built

- Dash styles on a varying stroke, and joins and caps other than round on a varying stroke.
- Other cuts that reuse the shared cut (the lasso split, the Brush, Combine and Smooth) keep their nominal stroke
  unless they go through the Eraser's line path. The Eraser's line cut keeps each piece's share of the profile
  (`flare_tools::common::cut_width`, one shape per piece) and has a test; the others are not checked for it.
- XFL import and export of Animate's own width data (the format is not publicly documented).
