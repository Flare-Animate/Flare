# Attribution

Flare takes features from related projects. Where code is copied or closely followed, the licence
asks for a notice, which is kept here. Where a feature was only read about (its documentation, its
decision records and its interface), and rebuilt in Flare's own code, the source is named so the
lineage is known.

## AniCraft

Copyright (c) 2026 ArtCraft Team and the AniCraft contributors, MIT OR Apache-2.0.
Source: <https://github.com/storytold/anicraft> (its `docs/parity.md`, its decision records under
`docs/adr/`, and the behaviour its interface documents).

Rebuilt in Flare's own code, following the behaviour those documents describe (no source file was
copied; the Flare code is new and fitted to Flare's document model):

Adapted from AniCraft, not only read: its shape hints (its ADR 0023, `crates/doc/src/hints.rs`,
`crates/geom/src/morph.rs` for the hinted morph, `crates/engine/src/cmds_hints.rs` and `src/shape_hints.rs`).
The code is fitted to Flare's contour morph and command batches: `crates/foundation/flare-document/src/hints.rs`,
`crates/foundation/flare-eval/src/morph_hints.rs`, `crates/editing/flare-tools/src/hints/` and
`crates/presentation/flare-animate/src/workspace/shape_hints.rs` with `shape_hints_view.rs`. Copyright (c) 2026
ArtCraft Team and the AniCraft contributors, MIT OR Apache-2.0; the licence texts are in
[third_party/anicraft](third_party/anicraft/README.md).

Adapted from AniCraft, not only read: its variable-width strokes, the width profile and its monotone
interpolation, the built-in profiles, and the Width tool's gestures (its ADR 0018, `crates/doc/src/width.rs`,
`crates/engine/src/cmds_width.rs` and `src/widthtool.rs`). The code is fitted to Flare's document model and
command batches: `crates/foundation/flare-document/src/width/`, `crates/editing/flare-tools/src/width/` and
`crates/presentation/flare-animate/src/workspace/tools/width.rs`. The licence texts are kept in
[third_party/anicraft](third_party/anicraft/README.md).

Rebuilt in Flare's own code, following the behaviour those documents describe (no source file was
copied; the Flare code is new and fitted to Flare's document model):

- Find and Replace panel (its ADR 0058, the Find window): `crates/presentation/flare-animate/src/workspace/find_panel.rs`
  on the engine `crates/editing/flare-editor/src/find`.
- Combine Objects, Union, Intersect, Punch and Crop (its ADR 0073, groups and combine objects):
  `crates/editing/flare-tools/src/combine`.
- Gradient Transform, the handles of a gradient's ends and a picture fill's origin (its ADR 0074):
  `crates/editing/flare-tools/src/gradient_transform`.
- Lasso Fill, the freehand loop filled with the fill colour (its lasso modes, ADR 0142):
  `crates/editing/flare-tools/src/lasso/fill.rs`.
- Movie Explorer, the movie as a tree with a search (its ADR 0058): `crates/editing/flare-editor/src/explorer`.
- Expand Fill, Soften Fill Edges and Convert Lines to Fills (its Modify > Shape commands, as its
  documentation and interface describe them): `crates/editing/flare-tools/src/grow`. The
  geometry is Flare's own: the boundary band is the union of capsules on `i_overlay`, not
  AniCraft's planar outline code.

Read for the file format only, and written again in Flare's code (no source file copied): the
`.anicraft` importer in `crates/io/flare-import/src/anicraft/`, from the envelope and document
definitions in AniCraft's `crates/doc`, `crates/engine/src/format.rs` and its `path_table.rs`, and
the path data format in `crates/geom`. The document is described in [docs/ANICRAFT.md](docs/ANICRAFT.md).

- Snap Align, the smart guides a selection lines up by while it is moved, and View > Snapping's options. AniCraft's
  snap engine (its ADR 0076, `crates/engine/src/snap.rs`) gives the snap order, the reach in screen pixels and the
  Must Be Close, Normal and Can Be Distant steps; AniCraft's own parity document lists Snap Align as not built, so its
  alignment is Flare's own, designed in [docs/decisions/SNAP-ALIGN.md](docs/decisions/SNAP-ALIGN.md). Code:
  `crates/editing/flare-tools/src/snap_align/` and `crates/presentation/flare-animate/src/workspace/snap_align.rs`.
  Copyright (c) 2026 ArtCraft Team and the AniCraft contributors, MIT OR Apache-2.0; no AniCraft source file was copied.

If a future change copies a file from AniCraft, this file gets its licence text and the copied file's
path, and the licence text is kept in the repository next to it.

Adapted from AniCraft, not only read: its Paint Brush (its ADR 0068 and ADR 0093, `crates/engine/src/cmds_brush.rs`
`paint_stroke` and `simplify_profile`, and the Paint Brush's options in `src/brushtool.rs`): a drag laid as a
variable-width line in the stroke colour, its width profile simplified from the pressure and tapers. The code is
fitted to Flare's brush model and width profiles: `crates/editing/flare-tools/src/paint_brush/` (the line, its
profile, its settings and the layer commands), the Paint Brush's options in
`crates/presentation/flare-animate/src/workspace/panels/paint_brush_options.rs` and the stroke it lays in
`crates/presentation/flare-animate/src/workspace/gestures_freehand.rs`. Copyright (c) 2026 ArtCraft Team and the AniCraft
contributors, MIT OR Apache-2.0; the licence texts are in [third_party/anicraft](third_party/anicraft/README.md).

Adapted from AniCraft, not only read: its Rectangle and Oval Primitives (its ADR 0142, `crates/doc/src/primitive.rs`,
`crates/engine/src/cmds_primitive.rs` and `crates/geom/src/path.rs`, `corner_rect`, `oval_part` and `ellipse8`): the
parameters, the outlines they draw, the checks that a path is still the outline they draw, and the commands that
draw, set and read a primitive. The outlines are ported to Flare's path segments in
`crates/foundation/flare-document/src/primitive/outline.rs`; the model and the placement check are in
`crates/foundation/flare-document/src/primitive/mod.rs`; the commands are `crates/editing/flare-tools/src/primitive/`
(the handles in `handles.rs`); the import of AniCraft's primitive is `crates/io/flare-import/src/anicraft/primitive.rs`;
and the desktop and browser tools, handles and Properties section are in `crates/presentation/flare-animate/src/workspace/`
(`tools/primitive.rs`, `tools/primitive_view.rs`, `panels/properties_primitive.rs`).
Copyright (c) 2026 ArtCraft Team and the AniCraft contributors, MIT OR Apache-2.0; the licence texts are in [third_party/anicraft](third_party/anicraft/README.md).

## Other sources

- Asset Warp's moving-least-squares deformation is from Schaefer, McPhee and Warren, "Image Deformation
  Using Moving Least Squares" (SIGGRAPH 2006), implemented from the paper.
- The original Flare archive under `original/` is re-implemented from, never linked or copied; see
  [AGENTS.md](AGENTS.md).

Adapted from AniCraft, not only read: Envelope and Distort, the bicubic Bézier patch that bends an outline and the
distortion frame, and the Free Transform tool's handles for both (its ADR 0080 and ADR 0142, `crates/geom/src/envelope.rs`,
`crates/engine/src/cmds_envelope.rs`, `src/shape_envelope.rs` and `src/shape_distort.rs`). The code is fitted to Flare's
document model, where a bend is baked into a shape's outline and each release is one undo step:
`crates/foundation/flare-document/src/envelope/`, `crates/editing/flare-tools/src/envelope/`,
`crates/presentation/flare-animate/src/workspace/tools/bend.rs` and `bend_view.rs`. Copyright (c) 2026 ArtCraft Team and
the AniCraft contributors, MIT OR Apache-2.0; the licence texts are in [third_party/anicraft](third_party/anicraft/README.md).

Adapted from AniCraft, not only read: Layer Depth, Animate's Layer Depth with the camera's parallax (its ADR 0082,
`crates/doc/src/camera.rs` for the depth view `view`, `depth_at` and the depth keys, `src/layer_depth.rs` for the
panel's track and its frame keys, and its `docs/adr/0082-camera-depth-attaching-and-colour.md`). The pinhole formula,
the depth range and focal length, the rule that the camera at rest draws every layer as drawn, the keys that tween
linearly and hold outside, the first key keeping the past, and the track laid out by parallax are AniCraft's. The code
is fitted to Flare's document model (`Layer` keeps its depth and keys by frame, commands are batches and every edit is
one undo step), its evaluator and publisher (`crates/foundation/flare-document/src/depth.rs`,
`crates/foundation/flare-document/src/camera.rs`, `crates/foundation/flare-eval/src/depth.rs` and `camera.rs`,
`crates/editing/flare-commands/src/layers/depth.rs`, `crates/presentation/flare-animate/src/workspace/panels/layer_depth.rs`).
The `.anicraft` import of the depth, the keys, the attachment and the camera is `crates/io/flare-import/src/anicraft/`.
Copyright (c) 2026 ArtCraft Team and the AniCraft contributors, MIT OR Apache-2.0; the licence texts are in
[third_party/anicraft](third_party/anicraft/README.md).
