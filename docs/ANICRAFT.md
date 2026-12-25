# AniCraft documents

AniCraft (storytold/anicraft, MIT OR Apache-2.0) saves a document as a `.anicraft` file. Flare
imports it through `flare-import` (`crates/io/flare-import/src/anicraft/`), by the extension, on
every surface: File > Open on the desktop and in the browser, `flare import` and `import_project`
(MCP). Flare does not write `.anicraft` files.

## Provenance

The file layout was read from AniCraft's source for behaviour only: the envelope that
`craft-anicraft-format` writes (its `format`, `version`, `generator`, `paths` and `document` fields),
the document's serde field names in `crates/doc`, the shared path table (`path_table.rs`), and the
path data format (`crates/geom`). The importer is new code written from those facts; no file was
copied. The reference clones were read-only and sit outside the repository.

## Container

A `.anicraft` file is one JSON object, read as UTF-8 text:

| Field | Content |
| --- | --- |
| `format` | `"anicraft"`; any other value is refused |
| `version` | the envelope version; Flare reads up to 6 and refuses a newer file, naming the version |
| `generator` | the program that wrote it; not used |
| `paths` | the shared path table: each entry is SVG path data (`M0 0L10 0Q5 5 0 10Z`) |
| `document` | the document: `stage`, `scenes`, `library`, `bitmaps`, `sounds` and the rest |

A shape's `path` is either an index into `paths` or the path data written in place. Path data uses
absolute `M`, `L`, `Q`, `C` and `Z` only; a relative or arc command drops its shape with a note.

## What is imported

- The stage (size and background) and the frame rate.
- Scenes, in order. A file from before named scenes has its timeline as "Scene 1".
- Layers: name, visibility, lock, outline colour, folder layers and parents. The layer order is the
  file's: index 0 is the bottom.
- Keyframes: each becomes a frame span lasting the keyframe's length.
- Paint Brush lines (a shape with no fill and a stroke, width profile and all) come in as strokes with their width
  profile, so the Width tool still reshapes them.
- Shape hints: a keyframe's hints, kept on the shape tween it starts (at most 26, `a` to `z`), where the
  keyframe holds one shape. A hint on a keyframe that starts no shape tween, or on a group or a frame of
  several elements, is reported and not kept. Points are in the layer's space, as AniCraft writes them, so
  they land on the outline without conversion; a hint that is not placed on its outline changes nothing.
- Asset Warps (ADR 0079): a warped shape keeps its outline as drawn and its pins, each moved by the element's
  transform, and Flare bends it when it is drawn. Flare bends each point of the outline by the pins (the
  rigid moving-least-squares warp, as AniCraft's); AniCraft bends a mesh and maps the outline through it. The
  pins land exactly on both; between them the outline can differ slightly, and the import says so. Flare's
  mesh has 4 to 48 cells, so a resolution outside that is clamped and noted. A warp with more than 64 pins
  is dropped (Flare's limit), and a warp whose outline was edited since (its fingerprint no longer matches,
  as AniCraft also ignores) is dropped with a note. A warped shape is never a primitive.
- Rectangle and Oval Primitives: a shape whose outline is the one its parameters draw (checked point by point, placed where the element's transform puts it) comes in as a primitive, with its corner radii, angles, hole and closing. An outline that is not the one its parameters draw, a merged shape, or a warped one comes in as a plain shape, with a note.
- Shapes: the path (moved by the element's transform), a solid fill, a linear or radial gradient
  (spread Pad, Reflect or Repeat), a picture fill from the library (tiled or once, with its matrix),
  and a solid stroke whose width follows the transform's scale. A stroke's width profile (its width
  points, as the Width tool makes them) is kept, and scales with the stroke. Merged drawings keep their flag.
- Symbol instances, with their transform. A group becomes a Graphic symbol of its members.
- A keyframe holding several elements becomes one Graphic symbol with an instance, one layer per
  element. The symbols made this way are named "Frame contents".
- The library: each symbol with its timeline and kind (Graphic, MovieClip or Button). A symbol that
  holds an instance of itself, directly or through others, has that instance dropped.
- Library bitmaps: PNG data, decoded and checked against the size the file names.
- Tweens: a shape tween stays a shape tween; a classic tween becomes a linear tween and the note
  says its ease is not carried.
- Layer depth: each layer's depth behind the stage, its depth keys (tweened linearly, as in Flare) and whether
  it is attached to the camera. A layer with keys that are not valid (two on one frame, or too many) keeps its
  one depth, and the note says so.
- A camera layer, in a scene: each keyframe's camera element is the camera at that keyframe. Its translation is
  the centre, the length of its x axis the zoom and its angle the rotation. A scene has one camera layer; a
  second one, a camera layer with no camera element, or a camera layer in a symbol is reported and left out.

## What is reported and not imported

Each one is a note in the import's report, with the place it is in:

- Text elements, camera elements in layers that are not camera layers, guide and armature layers. A mask
  layer imports as a normal layer and is noted. A camera's colour effect is not imported (Flare's camera has
  none).
- Sounds (the count is reported) and the sound on a keyframe.
- Motion paths, frame scripts, filters and events on instances, blend modes other than
  Normal, and colour effects on instances.
- A radial gradient's focus and matrix: the gradient is drawn round.
- The fill rule of a shape and a stroke's style (its caps, joins and dashes are read as the stroke's own).

## Limits

The file is read whole and must be at most 64 MiB. Within it: a path holds at most 200 000 commands,
the path table 500 000 entries, the library 10 000 symbols, a timeline 4 096 layers, the file 500 000
elements, and groups and symbols nest 32 deep. Notes are kept to 1 000. A layer whose frames overlap
or do not fit is not imported and is noted. A refused file changes nothing, because the document is
built as one command batch and applied whole.

## Tests

- `crates/io/flare-import/src/anicraft/path_tests.rs`: path data, its errors and its limit.
- `crates/io/flare-import/tests/anicraft.rs`: the fixtures in `tests/fixtures/anicraft/` (`basic`,
  `library`, `paints`, and the refused `future` and `not_anicraft`).
- `apps/flare-cli/tests/project/anicraft.rs` and `apps/flare-mcp/tests/import_anicraft.rs`: the
  command line and the MCP server import a file by its extension.

The fixtures were written by hand from AniCraft's serde definitions, not saved by AniCraft's own
serializer, because that code is not built in this environment. A fixture that disagrees with a real
AniCraft file would show up as a refusal or a note, not as wrong geometry; the first real saved file
should be added as a fixture.
