# Architecture

## Crates

Crates sit in layers under `crates/`, and dependencies point down this list: a crate depends
only on layers above it in the table (and on earlier rows of its own layer), never below.
Executables are in `apps/`. The folders mean:

- **foundation**: the model and the pure functions over it, including text shaping and sound decoding.
- **editing**: how a document is changed and how the tools turn gestures into changes.
- **io**: file formats, in and out (the project container, XFL, SWF).
- **adapters**: integrations with the Flash ecosystem: recognising its files (`flare-flash`) and running its player (`flare-ruffle`).
- **services**: rendering, background work and the operating system.
- **presentation**: egui widgets and the workspaces built from them.

| Layer | Crate | Responsibility |
|---|---|---|
| foundation | `flare-core` | Typed IDs (UUIDv7), `FrameRate`, `DocumentPoint`, `Transform2D`, `Rgba8`, effect parameter sets with a scale (`fx_params`, which `flare-fx` scales its lengths with), and a bounded, typed, backend-independent shader graph (`shader`). No I/O. `flare_core::experimental` holds unstable work that is not wired into documents, commands or any front end; it has ViewSpace Keys (`experimental::viewspace`, see [experimental/VIEWSPACE.md](experimental/VIEWSPACE.md)). |
| foundation | `flare-fx` | Layer effects as a node graph, OpenToonz's FX schematic in small: the graph (a Layer node, an Output node and effect nodes between them, built only through checks: no loops, inputs that fit, settings in range, at most 32 nodes), the edits that make a new graph from an old one, `name=value` settings as text, and the pixel work (blur, drop shadow, glow, color adjustment, tint, opacity, snow, merge) on premultiplied pictures. Lengths scale to the picture through `flare_core::fx_params`. No I/O. See Layer effects below. |
| foundation | `flare-game` | The game description and its world: entities with typed components, the nine systems (physics, trigger zones, hooks, camera, sprites, particles, audio, UI and the script placeholder) in a fixed order, a fixed-timestep step, scripted input with named actions and deterministic runs. No window, sound or file access. See [GAME.md](GAME.md). |
| foundation | `flare-document` | The document model and its validation, including a bounded library of named shader-graph assets. No GUI, GPU, database or async code. |
| foundation | `flare-eval` | Pure frame evaluation: document + scene + frame to placed instances and drawn shapes. |
| foundation | `flare-text` | Text to vector outlines: shaping with `parley`, glyph outlines with `skrifa`. Holds the font database, so it is created off the UI thread. Also the Google Fonts catalog (`google`, from `data/google-fonts.tsv`) and the check that downloaded files are the family's fonts; it downloads nothing. |
| foundation | `flare-audio` | Sound: decoding with `symphonia` (WAV, MP3, Ogg Vorbis, FLAC, with size limits), a pure stereo mixer that plays a whole sound or an excerpt (a scrub), the waveform summary the timeline draws (`Peaks`), the events a front end sends to the sound card, and lip sync's reading of a voice (`lipsync`: ten mouth shapes, a built-in analysis of each frame's loudness, zero crossings and four frequency bands, and Rhubarb Lip Sync's JSON read as untrusted input). |
| foundation | `flare-i18n` | The words of the interface: Fluent files per language and section under `localizations/`, compiled in, with English as the fallback; a build script finds the files, and `has_key` lets a `tr!` check its key while the program is built. |
| foundation | `flare-profile` | Workspace profiles as data: rooms, dock trees, toolbars and defaults, read through checks (size, depth, ranges, every panel placed). Four built in, as JSON in `data/`. |
| foundation | `flare-input` | What a pointing device reports: samples with position, pressure and device kind, the pressure-to-width curve, and the stabilizer that steadies a hand (`Steady`: a moving average, one that catches up with a still pen, or a line pulled on a string). A mouse is just full pressure. `PenFeed` carries a native source's pressure to the stage. |
| foundation | `flare-tween` | Interpolation and easing, cubic-bezier keyframe handles, extrapolation, in-betweens of strokes and of rasters. See Tweening below. |
| foundation | `flare-rig` | Skeletal rigs for symbols: bones, keyed poses, forward kinematics and bounded IK, as pure data and functions. See Symbols and rigging below. |
| foundation | `flare-mannequin` | The posable reference figure, a 3D drawing figure: a man's or a woman's body with seven proportions, seventeen joints held to anatomical limits, built-in poses (`data/poses.json`), forward kinematics, one smooth skinned surface built from cross-sections, a camera that turns round a focus, slides and zooms toward a point, with optional perspective, copying a pose from marks on a picture, and a software renderer that shades it with guide lines, an outline and a floor shadow; posing by dragging any part with pinned hands and feet, by rings that turn one axis, by a turn about the line of sight or a two-bone reach; a bounded, versioned JSON form and a `Request` the command line and MCP server build a figure from. See The reference mannequin below. |
| editing | `flare-commands` | The vocabulary of edits (`Command`) and applying a batch as one validated step, including atomic shader-library replacement. |
| editing | `flare-history` | `EditorSession`: undo and redo over validated edits, snapshots, the saved mark. |
| editing | `flare-editor` | Operations built on commands: frame and keyframe operations, in-place symbol editing support, the shader graph library's add, replace and remove (`shader_library`), which the Shaders panel, `flare shader` and the MCP server all use, and the Library's pictures and videos (`media`: what they are, adding a picture, placing one on the timeline as a clip, trimming a clip's start and removing one). |
| editing | `flare-tools` | What the tools compute with no window, a folder for each tool with its code and tests: the Pen's paths and the shape a finished path makes, the Pencil's smoothing, the Brush's pressure-sensitive outlines (one width function for the outline and the live preview, with speed and tapers), nibs, pressure profiles and bounded JSON preset collections, the Free Transform handles, selection and lasso picking, Edit Multiple Frames (the keyframes a range shows, picks and transforms), the anchor point tools, the Magnet (`magnet`: pulling the points of lines and shapes near a point with a smooth falloff, adding points where a line is too sparse to bend), the Ruler and the Mirror, the Magic Wand (picking the pixels of a bitmap by color and clearing them), placing the reference mannequin on a layer (`mannequin`), a video brought in to draw over (`video`: what an import makes and whether it fits, and the symbol and layer it becomes), and the operations of the Paint Bucket, Ink Bottle and Eyedropper, the Eraser (cutting fills and lines along its path with `i_overlay`, or deleting whole elements) and the vector erasers (`eraser::vector`: the same cut deciding which whole shapes a tip touches or a box or loop holds; `eraser::segment`: a line split where the edges of the lines crossing it meet it, a thin fill sliced along them), Merge Drawing (`drawing::merge_into`: a merged shape's fill cutting and joining the keyframe's merged drawing, with the cutting the Eraser uses), Text, grouping, the clipboard, alignment, tweens and Graphic playback, and lip sync (`lipsync`: a mouth Graphic's span turned into Single Frame keys of its drawings, from a mapping of shapes to frames). |
| editing | `flare-stopmotion` | The stop-motion domain as data: a capture session, its frames, onion skin and the timeline it exports to. No camera is opened here (`NoCamera` answers with a named error). |
| io | `flare-storage` | The `.flare` SQLite container with compressed CBOR records: save, load, revalidation (including shader graph node validation), crash recovery files. |
| io | `flare-import` | Import: XFL directories, zipped modern `.fla` files and Flash movies (`.swf`) into a Flare document, with a diagnostic for everything it cannot carry over; a Toon Boom Harmony scene (`.xstage`) as its stage, rate and columns, with a note that the drawings stay in Harmony; and a video read into an open document to draw over (`import_video`). Formats it will not read are refused by name with the export route, listed in [INDUSTRY-FORMATS.md](INDUSTRY-FORMATS.md). |
| io | `flare-ffmpeg` | Video through the system's ffmpeg: the containers Flare writes no other way (AVI, Matroska, WebM, MPEG, Flash video) and the movies it reads (MP4 and the same set), whole or sampled at a rate and size as reference pictures handed over one at a time (`probe`, `read_frames`). A program run with a list of arguments and a time limit, never linked or bundled; without it, a typed error names ffmpeg. |
| io | `flare-as3` | A Flash movie's ActionScript 3 as data, for keeping old Flash games running (issue #230): the classes its DoABC blocks define with their members (`outline`), one class written out as a declaration with its method bodies listed as instructions (`class_source`), its strings with what uses each (`strings`), and strings replaced (`patch_strings`) by rewriting only the string section of each block's constant pool, so every other byte and tag is kept. The ABC reader feeds a bounded stack interpreter that prints expressions, calls, assignments, returns and simple forward conditionals. Unsupported operations, malformed stacks, exception handlers and jumps outside structured blocks fall back to the instruction listing for the entire method. No script executes. |
| io | `flare-export` | XFL export: a Flare document as an XFL folder or a zipped `.fla`, with a diagnostic for everything the format cannot hold exactly. |
| io | `flare-publish` | SWF publishing: a document as a SWF with its symbols kept as sprites and its tweens baked, encoded with Ruffle's `swf` crate; a file written whole or not at all. |
| io | `flare-moho` | Moho and Anime Studio projects and BVH files, read into a typed model with every size and depth bounded. See [MOHO.md](MOHO.md). |
| io | `flare-toonz` | Toonz (OpenToonz lineage) files: scenes, palettes and levels. [SURFACES.md](SURFACES.md) says what is imported. |
| adapters | `flare-flash` | Container signature inspection only (SWF/ZIP/CFB prefixes). Not a parser. |
| adapters | `flare-ruffle` | Ruffle, the Flash player: Test Movie publishes a SWF and plays it in an external Ruffle process, kept at arm's length (private directory, no shell, one argument). |
| services | `flare-render` | CPU rasterization (vello_cpu), PNG output, hit testing, what the paint tools find under a point (on a line, on a fill, inside an outline), a mask of where the lines leave ink, which the Paint Bucket finds an area in, and CPU evaluation of procedural shader graphs to bounded RGBA images (`render_shader`). |
| services | `flare-runtime` | Work that must stay off the UI thread: workers for drawing, files, sound, text, pixels (the Magic Wand, Blur, Smudge, and the Brush and Eraser strokes on raster layers, which the pixels worker keeps between steps, and Convert to Bitmap, which `convert_to_bitmap` draws between `flare_tools::to_bitmap`'s plan and edit) and a video brought in to draw over, with latest-wins where only the newest matters and an inline mode for tests; image export; lip sync from start to end (`lip_sync`: decode, read the shapes, place them), running Rhubarb Lip Sync as a program with a time limit when it is installed. No UI types. |
| services | `flare-video` | The movie as an MP4, or a QuickTime movie (the same file with QuickTime's brand), with its sound, made in pure Rust: H.264 from `rusty_h264`, AAC-LC from OxideAV's `oxideav-aac`, the container from `muxide`. Frames are drawn, encoded and written one at a time, the cued sounds mixed and encoded beside them, and the file appears only when whole and never over another. Desktop only: the web build does not carry it. |
| services | `flare-pose` | Finding a person's pose in a picture for the mannequin: MoveNet SinglePose Lightning (Google's pose estimation network, Apache-2.0, built in from `data/`) run on the CPU by RTen, a pure-Rust ONNX runtime that also builds for the browser; a look at the whole picture, then closer looks round the person while they are surer; the seventeen points found become `flare_mannequin::Marks`. No UI types. See The reference mannequin below. |
| services | `flare-tour` | The interactive tour: steps (a stable widget id, a message key, what finishes the step), a run that walks them and advances on the event a step waits for, and the map of where the interface drew each target this frame, so a step whose widget is not on screen falls back to a centred note. Tours for the welcome and every lesson, and `describe` for the command line and MCP. No window. See [UI.md](UI.md). |
| services | `flare-recent` | What a list of recent projects knows: each file's time and size read off the UI thread, its kind, the search over names and folders, and the sorting. No UI types. |
| services | `flare-tablet` | A tablet pen's pressure from the operating system where the window system does not pass it on: one gated module per system, each writing into `flare-input`'s `PenFeed`. Today the X server's XInput2 raw events (Unix), with the check for a plugged-in pen that picks XWayland, and a local AppKit event monitor (macOS), the one module with `unsafe`, which is why this cannot live in `flare-input`; what its events mean is decided in a safe module beside it. A Windows module is still to come. |
| services | `flare-platform` | What a desktop needs from the operating system: per-user directories (the `directories` crate), the sound card, native dialogs, recovery prompts, the Dock icon of a program run outside an app bundle (its one module that may use `unsafe`, for AppKit), and the threads for publishing, exporting, test movies and downloading fonts. No UI types. |
| services | `flare-webfonts` | Downloading Google Fonts families off the browser: one blocking `ureq` request per file (rustls, a size limit and a time limit), the files checked by `flare-text` and kept in a cache directory, one folder per google/fonts commit. Used by `flare-platform`, `flare-cli` and `flare-mcp`; a browser uses its own `fetch`. |
| presentation | `flare-ui` | Shared egui building blocks: palette and type, the icon set, small widgets, the color picker with a number on every track (`color_picker`, hue, saturation and brightness counted over sRGB), the stage's pan, zoom and turn math (`view`, with `view::turn` turning painted shapes), and a modifier tapped on its own (`tap`). |
| presentation | `flare-dock` | The dockable panel layout: which panels exist (`Pane`), where each one is (docked in the tree or an icon in the strip, `Layout`), how they are arranged by default, moving a panel between the dock and the strip, keeping the panels' sizes when the window changes size so the stage gives way (`keep_panel_sizes`), and reading and writing a saved arrangement as untrusted input (size-capped, every panel exactly once, else the default). |
| presentation | `flare-menubar` | The menu bar with no window in it: every command (`MenuAction`), the menus and their order, shortcuts, icons and what each item is called for the state of what it toggles (`LabelState`). Shared by the native macOS menu and the in-window one. |
| presentation | `flare-shell` | The window shell as a library: one winit event loop, egui-winit input, egui-wgpu painting and the native menu, in `ui/`. `flare-desktop` runs it on a desktop and `flare-android` on a phone's activity, so neither app depends on the other. |
| presentation | `flare-animate` | The Animate-style workspace built from them: stage, timeline, panels, and, in `workspace/tools/`, what the workspace does for each tool (wiring pointer events and settings to what `flare-tools` computes). No window or GPU code. |
| apps | `flare-cli` | Headless project editing and export, including import/export/list of portable shader graph assets and rendering frames through a named shader stack (`flare shader`; see [SHADERS.md](SHADERS.md)). |
| apps | `flare-desktop` | The desktop program: starts `flare-shell`'s window with the workspace (arguments, recovery, locale). The window itself is `flare-shell`'s. |
| apps | `flare-web` | The same workspace in a browser tab (eframe on a canvas); compiles for `wasm32-unknown-unknown` only, see [WEB.md](WEB.md). |
| apps | `flare-mcp` | An MCP server over stdio for one open project, built on `rmcp`: agent tools over the same edit commands, with permissions and revision checks. |
| apps | `flare-android` | The same window shell on an Android activity, with the app's own data directory in place of the desktop's paths. See [SURFACES.md](SURFACES.md). |

The CLI and the desktop app edit documents through the same `flare-commands` commands and
render through the same `flare-eval` and `flare-render`. That is deliberate: there is one
set of semantics, and the UI is not allowed to have private ways to mutate a document.

## Document model

A `Document` has a frame rate, a `Stage` (size 1 to 16384 per side, background), ordered
scenes and a library of symbols. A scene or symbol owns a `Timeline`: layers ordered top
to bottom, each with a name, visible and locked flags, an optional folder it sits in, and non-overlapping `FrameSpan`s. A folder is a layer with no frames of its own that sits above the layers it holds (so a parent is always an earlier layer and folders cannot loop); hiding or locking it hides or locks them. A motion guide is a layer that is never drawn: while a layer below it tweens an instance, the instance rides along the guide's first shape from its start to its end (by length) instead of going straight to the next position. A scene may have one camera layer, also never drawn, whose spans hold `Camera` keyframes (the point of the scene at the middle of the picture, a zoom from 0.01 to 100, and a rotation); a motion tween between two keyframes moves the camera with the same Ease as an instance's. Each layer of a scene may also have a depth behind the stage, and depth keys over time, or be attached to the camera (`flare_document::depth`; [decisions/LAYER-DEPTH.md](decisions/LAYER-DEPTH.md)): `flare_eval` then sees each layer through the camera at its own depth, draws the layers deepest first, and `flare_publish` uses the same per-layer views. `flare_eval::evaluate_frame` applies the camera's view to the whole scene, so every render, export and preview shows the camera's picture, and `evaluate_frame_without_camera` gives the scene as it is edited. A symbol cannot hold a camera. Hidden, absent at a frame or not yet keyed, the camera is the scene as drawn. An armature layer (Animate's, made by the Bone tool) holds `Content::Armature` keyframes and nothing else: an `Armature` is a rig of up to 256 joints, each carrying one symbol instance at rest with a point and a parent that comes before it (so the joints are trees and are posed in one pass), and a pose, one turn per joint and a shift per root. A joint's instance is drawn through its joint's matrix, the turns of every joint above it and its root's shift, so `flare_eval` places armature instances like any others (the level a publisher reads has one item per joint). Every keyframe of the layer is the same rig in its own pose, so its instances repeat from one keyframe to the next (validation counts them once per layer) and keep their symbol's clock through the poses; a motion tween runs from one pose to the next. A change of rig (`RigEdit`: a joint added, a bone taken away, a limit) is made to every keyframe alike and moves nothing that stays.

A span is a held exposure: start frame, positive duration, `Content` (`Empty`, `Shape` or
`Instance`) and an optional linear `Tween`. An empty keyframe is a span with `Empty`
content, which is not the same as having no span. A held exposure is one span, never many
cloned keyframes.

A `Shape` is a validated path (move/line/cubic/close, segment count capped), a fill, an
optional `Gradient` (painted instead of the solid fill, in the shape's own coordinates, so it follows
transforms: linear or radial, 2 to 15 stops in order of offset, a spread of pad, reflect or repeat;
`flare-document` `gradient.rs`), or instead of that a `BitmapFill` (`bitmap_fill.rs`: a library
bitmap, the transform that places its pixels in the shape's coordinates, tiled or shown once in its
rectangle, and smooth or pixelated), and an optional `Stroke` (width, color, and how its ends and corners look; round by default). An `Instance` references a symbol and carries a full
finite 2D affine matrix (shear and reflection are preserved, not decomposed away).
A symbol has a kind: Graphic, Movie Clip or Button. The kind is kept, edited in the Library, saved in the project and exchanged through XFL, and played as follows: a Graphic and a Movie Clip are parent-clocked, looping over their own length from the frame their instance starts on (a movie clip has no clock beyond that, and no scripts); a Button shows its first frame, the Up state, and its Over, Down and Hit states are not used. A Graphic instance also carries Animate's frame setting: Loop, Play Once (then holds the last frame), Single Frame, Loop Reverse (counts down and wraps) or Play Once Reverse (counts down, then holds the symbol's first frame), and the first frame it starts on; they are saved in the project and exchanged through XFL (`loop`, `firstFrame`).
Every instance also carries Animate's Color Effect (`ColorEffect`: None, Brightness, Tint, Alpha or Advanced), validated to Animate's ranges when it is set; each style comes down to a `ColorTransform`, a multiply and an add per channel on straight colors, which is also the SWF color transform. It is saved in the project (left out when none, so older files load unchanged) and exchanged through XFL (`color/Color`).

An instance, and a keyframe, can also carry a deformer (`flare_document::deform`): a grid of 2 to 16 columns and rows over a rest rectangle, or a bend line of 2 to 32 points, each kept as its rest pose and its posed points. An instance's works in its symbol's space and follows the instance; a keyframe's works in the layer's space and bends everything the keyframe holds, nested symbols included. Points between follow a Catmull-Rom surface (a grid) or curve (a bend line), which passes through every point, so a dragged point takes the artwork under it exactly there, and keeps straight lines straight at rest. A bend line's points can also carry a kind (`BendVertex`: Auto, Corner, Smooth or Cusp, with handles for the last two); its posed curve is a chain of cubic Béziers (`Bend::pieces`), an Auto point taking the handles a Catmull-Rom curve would have, a corner none, so lines without kinds bend exactly as before. `GridPreset` and `BendPreset` pose a deformer from its rest pose (squash, stretch, lean, bulge, pinch; straight, C, reversed C, S, Z). `flare-eval` bends the shapes an instance or a keyframe drew after walking them (`deform::bend`): each outline is taken into the deformer's space and bent piece by piece into cubic curves, a piece split in two while the bent curve strays more than 0.05 units from where the true bend runs (at most 64 pieces a segment), so a deformed drawing stays vector; strokes keep the width they showed, gradient ends and picture fills move with it, and pictures are left as they are with a warning. A bent shape keeps its identity for picking and takes a `phase` from the pose, so caches never mix two poses. A tween (a motion tween for an instance's, any tween for a keyframe's) goes from one keyframe's pose to the next point by point, eased like the matrix; a keyframe without a deformer counts as the other one at rest, so a tween bends in from straight or straightens out. Inserting a keyframe in the middle of a tween keeps the pose the tween showed there. `flare_tools::deformer` puts one on, moves a point and takes it off as command batches, for the stage tools, `flare deform` and the MCP tools `deform` and `get_deformer`. The project keeps deformers point for point (left out when none, so older files load unchanged); XFL cannot hold them, so an export writes the artwork unbent and says so.

Invariants, enforced by constructors and by `Document::new`, which reports every
violation as a `Diagnostic`:

- IDs are unique per kind, and instances only reference existing symbols.
- Symbols cannot contain themselves, directly or indirectly.
- Spans on a layer never overlap; durations are non-zero; frame arithmetic cannot overflow.
- A span's `content` is its first element, and `extras` hold more (shapes and instances only, at most `MAX_ELEMENTS`; a tween on such a keyframe is the first element's and the others are held), so a keyframe can hold what Animate's does; the project file writes `extras` only when there are some. `FrameSpan::with_elements`, `with_element`, `without_element`, `with_appended`, `with_element_moved`, `retimed` and `held` rebuild a span without ever losing an element. Everything reads every element: evaluation draws them bottom to top inside the layer (a tween applies to a single-element span only), `evaluate_level` lists them with their index, the SWF publisher gives each its own depth (a layer reserves one for its mask and one for each element of its fullest span, so depths do not move from frame to frame), the XFL writer puts them all in one `<DOMFrame>`, and the editor's frame operations (insert, remove, copy, paste, reverse, convert to keyframes) carry them all. [decisions/ELEMENTS.md](decisions/ELEMENTS.md) lists the stages.
- Coordinates and matrices are finite; stage and stroke sizes are bounded.

Nothing in the model derives `Deserialize`. Storage rebuilds documents through the same
validating constructors, so a file cannot smuggle in an invalid document.

## Editing

A selection names one element: `SpanRef` is the layer, the start frame of the span and the element's index in `FrameSpan::elements()` (0 for a span of one, so single-element behaviour is unchanged). A hit on the stage, Select All and a lasso each give one `SpanRef` per element. The desktop app's selection holds only what is on the stage at the playhead (its keyframe, or every keyframe in the Edit Multiple Frames bracket), checked again whenever the document, the playhead or the bracket changes: a keyframe left behind keeps its bounds, so a selection that outlived a playhead move put the Free Transform handles over the new frame's drawing and turned the old one. The operations of `flare-tools` (move, transform, restyle, delete, copy, duplicate, convert to symbol, group, break apart, path edits, arrange) act on the elements named. An edit rebuilds the span the element is in with `Command::RemoveSpan` and `Command::InsertSpan`, so it is one undo step with no new command; for several elements of one span `each_element`, `translate_many`, `transform_many` and `delete_many` edit the span once or one after another on a working copy, never from the same stale span. `bones` (the Bone tool and posing) turns a drag from one instance to another into an armature or a new joint of one (`connect`), pulls a joint toward a point by cyclic coordinate descent within the joints' limits (`reach`, `pose_joint`; a root is moved instead), keys a pose inside a keyframe by splitting it so the first part tweens into it, and detaches bones or releases the armature into plain keyframes; the desktop app, `flare bone` and the MCP bone tools all call it. `drawing::draw_shapes` decides where a new shape goes (the active layer's keyframe at the frame, a new keyframe up to the layer's own next one or of one frame, never sized by another layer, with the keyframe before it held across the empty frames up to it, or a new layer in a document with none) and refuses a locked, hidden, folder, mask, guide or camera layer; shapes marked `Shape::is_merged` are then merged into that keyframe by `drawing::merge_into`, which keeps the merged drawing below the keyframe's other elements; the desktop app, `flare draw-rect` and the MCP `draw_rect` all call it.

`EditorSession` owns the current document. `apply` takes a batch of `Command`s and runs
them against a working copy; the session only changes if the whole batch succeeds, and a
batch is one undo step. History keeps shared whole-document snapshots (bounded, 1000 by
default). Dirty state compares the current snapshot with the saved one, so undoing back to
the saved content is clean again. `revision()` is a cache key, not a dirty flag.

Every edit rebuilds the document, so anything a command does not touch must be carried
through explicitly (stage, layer flags, tweens). Tests exist for each of these because
dropping them silently was a real hazard.

Gestures (drawing, moving) are tool state until released and commit as one undo step.
Escape, a tool switch or losing the gesture cancels without touching the document. While a
move, scale, rotation or skew is held, the stage is drawn from a copy made by applying the
batch the release would commit (`flare_commands::apply_all`, outside the history), so the
artwork follows the pointer and what is let go is what was shown. The copy is redone only
when the drag moves, its pictures stay out of the frame cache, and only one is drawn at a time:
the render worker keeps just the newest request, so asking on every pointer move could leave a
fast drag with no picture at all.

Frame operations (insert/remove frame, insert/clear keyframe, blank keyframe) are pure
functions in `flare_editor::frames` from a layer and frame to a command batch. Copies get
fresh shape and instance IDs.

### In-place symbol editing

Entering a symbol builds a scratch document whose single scene is that symbol's timeline,
with its own `EditorSession`, so every scene tool works unchanged inside a symbol. Leaving
sends one `MergeSymbolEdit` to the parent: it replaces the symbol's timeline and adds any
symbols created inside, as a single validated step. If the parent rejects the result, for
example because it would create a symbol cycle, you stay in the symbol and the reason is
shown. Saving applies pending symbol edits first.

## Evaluation and rendering

While the stage pans, a render already in progress for the same drawing can finish before
the latest viewport is requested. The workspace fills newly exposed strips from up to six
cached views of the same snapshot and frame signature. It subtracts covered rectangles as
it goes to avoid painting translucent pixels twice. Uncached areas await the worker.

`evaluate_frame` is pure: no I/O, rendering or UI state. Instances are identified by their
instance path, so two uses of one symbol keep separate clocks and transforms. Hidden layers
are skipped. A span may also carry a `SpanInterp` (`flare-document`: a `flare-tween` family, easing and handles, optional in the project file so old files load unchanged). `flare_eval::span_fraction` uses it in place of the Ease slider; a span may also carry `PropertyEases`, a curve each for the position, the rotation with the slant, the scale and the color of a classic tween, which `flare-eval`'s `tween::Progress` uses for each part (`affine::interpolate_parts`), a part without one following the span's own; `inbetween_content` makes in-between keys (strokes through `interpolate_sequence`, other shapes through the contour morph, instances and cameras by their transform), and `flare_tools::tween` sets it and creates in-betweens as command batches. Linear tweens work for any finite 2D affine matrix, as Animate's do (`flare-eval`'s `affine` module): a matrix is split into translation, rotation, a skew and two signed scales (a reflection is a negative scale), and each is interpolated on its own, the rotation by the shortest arc. The ends and equal matrices come back exactly, and a change of handedness passes through a collapsed axis. Only a non-finite matrix fails, and the evaluator then holds the keyframe's own matrix and adds a message to `Frame::warnings` instead of failing the frame. A motion tween blends the instance's color effect too, as a `ColorTransform`, by the same eased fraction as the matrix, so color and motion keep step; an instance's effect is combined with its parents' on the way down, and each shape is recolored on its own (as Flash does: a faded symbol's overlapping parts show through each other), keeping its identity for picking and taking a new `phase`, so caches keyed on shape and phase never mix two colors. Pictures carry the combined transform to the renderer, which applies it to each pixel before premultiplying. `evaluate_level` gives each instance its own blended transform, which the SWF publisher writes on the placement. Depth (64) and node
count (100,000) are bounded.

`render` maps document units 1:1 to pixels from the top-left, draws fills then strokes in
paint order, and returns straight (non-premultiplied) RGBA8. Size is limited to 16384 per
side and 100 million pixels. Hit testing counts a fill (same non-zero rule) and a stroke (where it is drawn: with its
caps and joins, width scaled by the transform), so a line or an outline-only shape can be picked.
It returns candidates topmost first so callers can skip locked layers.

Onion skinning composites translucent copies of neighbouring frames (up to 12 before and
after, fainter with distance) beneath the current one using straight-alpha source-over
blending in `flare-render`. The ghosts are of the active layer only (and what it holds, for a
folder), evaluated by `flare_eval::evaluate_frame_of_layer`, so the frames around the drawing
being worked on are not lost among every other layer's; Edit Multiple Frames still shows every
layer, and frames selected in the timeline, edited together, show their own layer only. It is a display aid only: it is off while playing and never affects exports.

## Layer parenting

A layer may carry a `LayerLink` (`flare_document::timeline::link`): the id of the layer it follows
and the followed instance's matrix when the link was made (its bind). `flare-eval`'s `link`
module draws the follower through `now * bind⁻¹`, where `now` is where the first instance on the
followed layer sits at the frame (its classic tween and motion guide included, and its own link,
so chains compose), so making the link moves nothing and every later change of the followed
instance — translation, rotation, scale, skew, reflection — is passed on. A link to a missing
layer, a followed layer that shows no instance, or a chain deeper than `MAX_LINK_DEPTH` (32) is
drawn as no link. `evaluate_frame` multiplies it into the layer's parent transform (masks
included); `evaluate_level` multiplies it into each item's transform, a shape item carrying its
own `transform` for the SWF publisher. `flare_tools::layer_link::follow` makes or breaks a link
as one `LayerChange::Link` command and refuses loops and layers that are not art;
`spans_bounds_at` and `transform_many_at` carry the stage-space box and edit into the layer's own
space through `flare_eval::link_matrix`. The project keeps the link (left out when none); XFL does
not, and its export says so.

## Layer kinds and blend modes

A layer is a vector layer or a raster layer (`Layer::is_raster`); the kind decides only what the
Brush and the Eraser do on it (shapes, or pixels through `flare_tools::blend`), so the document
needs no new kind of content: a raster layer's paintings are bitmap instances like any other. A
layer also has a `LayerBlend`. `flare-eval` records every scene layer with effects or a blend mode
as an `EffectRun` (its run of shapes and bitmaps, its graph if any and its blend), and the renderer
draws that run inside a vello blend layer, so the layer is mixed with what is under it as it is
popped. The stage's own path for transparent layers gives a blended layer a run of its own and
lays it on with the same mode (`flare_render::blend::composite`).

## Layer effects (`flare-fx`)

A scene layer may carry an `EffectGraph` (`Layer::effects`, shared like the spans, so an undo
snapshot copies no graph). The graph is OpenToonz's and Tahoma2D's FX schematic for one layer:
node 1 is the Layer, the layer's own picture; node 2 is the Output, what is drawn in the layer's
place; the nodes between are effects with typed inputs (`over` and `under` for a merge) and
settings with ranges. Drop Shadow, Glow, Blur, Adjust Color (brightness, contrast, saturation,
hue), Tint, Opacity, Snow and Over are built. A graph exists only through
`EffectGraph::from_nodes`, which refuses a loop, an input from a node that is not there or from
the Output, a setting out of range and more than 32 nodes; every edit (`append` into the chain,
`connect`, `disconnect`, `remove` with the chain rejoined, `move_node`, `set_value`,
`set_fields`) builds a new graph through it, so a refused edit changes nothing. The plain graph
(the Layer straight into the Output) is kept as no effects; one with nodes not yet connected is
kept, as it is being built. Validation refuses effects on a mask, guide, camera or folder layer,
which draw nothing of their own, and on a symbol's layer (`EffectsOnSpecialLayer`,
`EffectsInSymbol`): effects inside symbols and on folders are not built.

`LayerChange::Effects` sets or clears a layer's graph as one undo step; `flare_tools::effects`
builds every edit as that command from the layer's current graph, or refuses it with the reason,
for the Effects panel, `flare fx` and the MCP tools alike.

Evaluation marks what each scene layer with effects drew (`Frame::effects`: an `EffectRun` with
the graph, the layer's range of shapes and bitmaps, the frame and the stage size), even a layer
that drew nothing, since snow makes a picture from nothing. At most 64 layers run their effects
at one frame (`MAX_EFFECT_RUNS`); past that a layer is drawn plainly and `Frame::warnings` says
so. `Frame::signature` takes in each graph's fingerprint (its picture, not where its nodes sit in
the view) and, for a graph that moves on its own, the frame, so a held drawing with snow is drawn
again each frame and one with a shadow is drawn once.

`flare-render` draws the frame in paint order; at a layer with effects it draws that layer's
shapes alone on a transparent picture, a margin wider than the view by the graph's reach (held to
1024 pixels and to the render limits), runs the graph over it (`flare_fx::run`) and lays the
middle back where the layer sits. The margin is why a shadow cast from just outside a zoomed view
still falls inside it. Lengths are stage units, scaled to the picture's pixels, so a shadow is the
same on a zoomed stage, in a PNG and in a video. The stage's path for transparent layers keeps a
layer with effects whole in one run. Outline view and the Paint Bucket's ink mask leave effects
out. Every raster export (PNG and the other stills, GIF, video, sprite sheets) goes through this.
SWF and HTML5 publishing and XFL export are vector formats with no place for a layer's graph:
each draws the layer without it and names the layer in its notes.

Snow is deterministic: each flake comes from the seed and its own number, and where it is
follows from the frame alone, so scrubbing back or exporting shows what the stage showed. Flakes
nearer the eye are larger, faster and brighter, sway as they fall, wrap round the stage and
never leave it.

A layer's graph is saved in its record as `effects` (absent when it has none, so files from
before effects load unchanged): each node's number, kind by name, inputs, settings by name and
place in the view. Loading rebuilds it through `EffectGraph::from_nodes`, so a damaged record is
refused by name rather than loaded; a setting the file lacks takes its default and one Flare does
not know is refused. The project's fingerprint is taken over the same records, so adding an
effect to an imported movie is an edit and it is no longer written back byte for byte.

What a graph costs is in [PERFORMANCE.md](PERFORMANCE.md). Each node keeps at most a picture the
size of the layer's while it is needed, and a blur costs the same whatever its radius (three
running-sum boxes each way).

## Storage

A `.flare` file is a SQLite database (`application_id` "FLAR", `user_version` 1, or the version the newest part it holds
needs: 2 for bitmaps up to 13 for a shape tween with shape hints (12 for a stroke that varies in width, 11 for Asset Warp, 9 for a mannequin model of the person's own); `records::check_schema_version` says which a build reads, and the browser asks
it too, getting the tables and the version to write from `flare-storage` rather than keeping copies) with a
`project` row (frame rate, stage) and an `entity` table with one row for each scene, symbol,
sound, source attachment and, for an imported file, its source (below). A row's payload is the record's fields as CBOR, compressed with zstd
(level 3, 256 KiB window, content size and checksum) when that is smaller, beside the record's
`codec`, its uncompressed `size` and the BLAKE3 `digest` of the stored bytes. A sound is one
record too: the length of its fields, the fields as CBOR, then the audio file as its own bytes,
not as text.

A bitmap is a record of its fields and its RGBA pixels, or, kept as a photo (`flare_document::Photo`, Animate's "Photo
(JPEG)" compression), a `photo` record of its fields, the JPEG and its transparency when it has any: its pixels are
the ones the JPEG decodes to, so a photo opened again is the same bitmap. Video import keeps its pictures as photos at
quality 92 unless asked to keep them lossless, and the Doc tab, `flare bitmap-compression` and the MCP tool
`set_bitmap_compression` store a library either way (`flare_tools::library::set_bitmap_compression`). A frame of video
takes about a ninth of the room as a photo: measured on a project with two imported videos (718 frames of 864x576 and
540x360), 438 KB a frame as zstd-compressed pixels against 49 KB as JPEG at 92; a better lossless method
(prediction then zstd) would have taken 227 KB. A file holding a photo is written as version 8, so an older build
refuses it by name.

The database is arranged to cost little: 1 KiB pages and an `entity` table without a second
index (`WITHOUT ROWID`), so an empty project is about 2 KiB and a large one about 1% over its
compressed records. Measured on a generated animation of 6,000 shapes, this is 1.0 MB where the
JSON in text columns was 7.3 MB; with a megabyte of sound, 0.96 MB against 3.8 MB. A raw binary
container of our own with the same records came out within 1% to 4% of that, which did not
justify giving up SQLite's atomic writes and the ability to open a project in any SQLite tool.

The records are made and checked in code that touches neither SQLite nor a compression library
(`records.rs`: a document to rows and rows to a document, with the checks; `codec.rs`: CBOR, the
digest, and the zstd frame header read by code of ours). zstd and the database are supplied from
outside: the desktop app brings the `zstd` library and SQLite, and a browser build brings a
WebAssembly zstd and a WebAssembly SQLite and gets exactly the same checks. The frame header is
read here (declared size equal to the record's, window no bigger than the writer's, a checksum,
no dictionary) before any decompressor is asked, so a record cannot be a decompression bomb
whichever zstd is behind it. A test (`scripts/tests/test_web_wasm.py`) compiles the browser
build's bridge to WebAssembly, runs it under node with the two npm libraries, has it read a
project `flare-cli` made and write one back, and has the desktop's code read that.

- Save writes a complete staged database next to the target and renames it into place, so a
  failed save leaves the previous file intact. The directory is not fsynced after the rename.
- Load treats the file as untrusted: defensive SQLite settings, schema trust off, a version check
  that refuses other versions, the entity count limited, each record's digest checked before it is
  decoded, its stated size limited before anything is allocated (256 MiB for one record: far
  above what drawing produces, and a bound all the same; save checks the same limits first and
  refuses, naming the part that is too large, rather than write a file that would not open) and the
  decompressor held to that
  size and to the window the writer uses (so a record cannot be a decompression bomb), CBOR
  nesting limited, and full revalidation through the document's constructors.
- An imported project can carry one `origin` record: the file it was imported from (a `.fla` or `.swf` as its bytes, an
  XFL folder as its files), with the fingerprint of the document the import made. It is laid out like a sound (the
  length of its fields, the fields as CBOR, then the bytes), capped at 256 MiB plus its fields and checked like every
  record (its size against the limit before anything is allocated, the stored digest, then the source's own digest
  after it is unframed, every size it states against the bytes that are there, names that stay inside the folder).
  Projects with no source have no such row and are no bigger than before; files from before the record still open;
  a build from before it refuses a file that has one. See [decisions/LOSSLESS.md](decisions/LOSSLESS.md).
- There is one version of the format. Files made before the records were compressed (JSON in
  text columns) are not read.

## Crash recovery

Autosave writes the main document to a separate recovery store (per-user app data,
`Flare/recovery`), never over the project file, so discarding changes really discards them.
A recovery file is a normal container named by document ID, so each document has one. It is
written only when there are unsaved changes and the interval (30 s by default) has passed,
and removed when the work is saved, undone back to clean, or deliberately discarded. On a
plain launch the newest recovery file is offered: recover, discard, or decide next time.
Recovered work counts as unsaved. An in-progress symbol edit is not included until it is
applied, and only the newest recovery is offered per launch.

## Automation (MCP)

`flare-mcp <project>` (an app, built on the `rmcp` SDK) serves the project to an AI agent over
stdio; stdout carries only protocol messages, which `rmcp` frames and validates. Tools are typed
(their argument schemas come from the parameter structs) and use the same commands, frame
operations and renderer as the UI, so validation, atomic batches and undo apply to agents
too. The server is read-only unless started with `--allow-write`, and nothing reaches disk
until the `save` tool. The exports (`export_png`, `export_gif`, `export_mp4`, `publish_swf`, `publish_html5`, `export_xfl`) and `import_project` are off
unless `--export-dir` is given; they write only a sanitized file name inside it, never overwrite (each file is made aside and
hard-linked into place only if the name is still free, `tools::export::keep_fresh`), and read
only from it. Mutating tools accept `expected_revision` (from `get_info`)
and fail on a mismatch, so an agent cannot overwrite changes it has not seen. Tool failures
are results with `isError` set, so the agent can read and react; arguments of the wrong shape
are protocol errors from `rmcp`.

## The tools (`flare-tools`)

A tool is a folder: `pen/`, `pencil/`, `brush/`, `free_transform/`, `selection/`, `subselection/`,
`add_anchor/`, `delete_anchor/`, `convert_anchor/`, `magnet/`, `ruler/`, `mirror/`, `paint/`, `eraser/`,
`text/`, `tween/`, `grouping/`, `clipboard/`, `arrange/` and `playback/`, each with its code and
its tests in files of its own. A tool depends on the shared `common` module (finding a span, bounds,
copies of what a span holds, path editing, cutting a shape by an area) and on nothing in another tool, so one can be read,
changed or removed alone; their tests may call other tools through `ops`. `ops` gathers the
operations a UI calls (`ops::translate`, `ops::restyle`, ...) under one name and holds none of
their code. What a tool computes belongs here; the workspace in `flare-animate` only turns pointer
events and settings into calls (the pen's `path_shape` builds the shape, `pen_tool.rs` wires the
mouse). The Brush's `brush::stroke_shape` is the outline a finished stroke leaves, and
`brush::lay_strokes` lays whole strokes as one undo step, with `brush::BrushRequest` reading a
profile and settings, so the desktop, `flare brush` and the MCP `brush_stroke` tool paint the same. The outline (`brush::curve`) blends
widths along a monotone cubic and cuts each span into as many pieces as it bends, and each round
end into as many as its radius needs, so a stroke stays smooth when the stage is zoomed far in.

## Text

Text is a shape that carries its source (`flare_document::TextSource`): see
[decisions/TEXT.md](decisions/TEXT.md) for why and for the rules. `flare-text` sets a source
into outlines with `parley` and `skrifa` (`TextEngine::shape`) and lists the font families
(`TextEngine::families`); `flare-runtime` runs both on the text worker (`TextJob::Set` and
`TextJob::Families`) and exposes them to the command line and the MCP server
(`text_shape`, `font_families`). `flare-tools` has `replace_shape` and `break_text_apart`. The
file keeps the source in an optional `text` record on the shape, so files from before text could
be edited open as plain outlines. `flare add-text`, `set-text`, `break-text` and `fonts`, and the
MCP tools `add_text`, `set_text`, `break_text` and `list_fonts`, are the same operations; both
take font files the person brings (`--font-file`) next to the system's.

Text can also name a Google Fonts family the machine lacks. The catalog of families
(`flare_text::google`, written by `scripts/fonts/google_catalog.py`) names each family's files in
the google/fonts repository at one commit, so the addresses never change, and the files are plain
TrueType that a browser may read. No library downloads: when a text job names a missing family,
the text worker answers `Done::FontsWanted`, the workspace hands the name to its shell
(`Workspace::take_font_downloads`), the shell downloads it its own way (`flare_platform::jobs::download_font`
on a thread, `fetch` in the browser) and gives it back (`Workspace::font_downloaded`, which sends
`TextJob::AddFonts`). Text to set waits for the family, so what is committed is in the right font
and one undo step; a preview is drawn at once in the fallback font and asked for again when the family
arrives. A family that cannot be had is reported and not asked for again in that session, and
the text falls back to the next family in its list. The command line and the MCP server download
before setting text (`flare_runtime::add_google_fonts`), and there a family that cannot be had is
an error naming it.

## Import (SWF)

`flare import <movie.swf> <out.flare>` (and File > Open, the browser's picker, and the MCP tool `import_project`) reads a Flash movie, found by what the file starts with (`FWS`, `CWS` or `ZWS`) rather than its name, using Ruffle's `swf` crate. The size a movie claims for itself once decompressed is checked before anything is allocated for it, and the counts of symbols, frames and keyframes are capped. Every shape character becomes a Graphic symbol and every sprite a Movie Clip symbol with a timeline of its own; the main timeline becomes one scene with a layer for each depth, the highest on top, and names given by Export Assets name the symbols. A SWF holds the position of each object on each frame, not tweens, so each frame an object changes on is a keyframe. The edges of a shape are turned into shapes by the same code as XFL's (`shapes_from`), so a stroke along a fill's boundary is its outline in both. Imported: stage size, frame rate and background; solid fills and strokes with their caps and joins; placements with their matrices and color transforms (as Advanced color effects, kept from frame to frame as a player keeps them, brought into Animate's ranges with a note). Reported and left out: gradients (a gradient takes the color of its first stop), picture fills, text, buttons, pictures, video, sound, scripts, filters, blend modes, masks and frame labels. The movie's bytes are kept with the document: publishing it as a SWF while unchanged writes the original file back byte for byte (`Published::original`), and an edited one is rebuilt. Verification is the movie `flare-publish` writes, imported back and drawn (`apps/flare-cli/tests/project/formats.rs`), and movies built tag by tag in `crates/io/flare-import/tests/swf.rs`, including every truncation and random damage.

## Import (legacy binary FLA)

A pre-CS5 `.fla` is not a zip but a Compound File Binary (OLE2) container, found by its eight-byte signature.
`flare-import`'s `legacy` module reads it; `import_path` and `import_bytes` (so the desktop app, browser build,
`flare import` and `import_project`) use the same reader. There is no official specification; the reader uses
the public reverse-engineering notes at [fla-decoder](https://github.com/eddiemoore/fla-decoder) and was checked
against the 159 genuine legacy files in the vendored Ruffle test suite (format versions 0x129, 0x138, 0x13f and
0x147). They are small test movies, not real projects, and none is known to come from CS3 or CS4.

The container reader is our own, bounded and safe: file size, directory entries and stream sizes are capped, a
sector chain that visits a sector twice is an error, and a stream that claims more than the file holds is refused
before anything is allocated. Read: the stream names (numbered `Page N`/`Symbol N`/`Media N`, or stamped `P N t`/
`S N t`/`M N t`) and so the era and the number of scenes, symbols and media; the stage size, frame rate (a 16.16
fixed-point number) and background color from a fixed record in `Contents`; the library table, the name and type
(graphic, movie clip, button) of each symbol and the name and class (bitmap, sound, video) of each media item; and
layer names, guide/folder hints, visibility and lock state from `Page` and `Symbol` streams. Layer-stream reads
have a total byte budget and per-stream limits. The import creates one scene per recoverable page and keeps the
recovered layer stacks on scenes and library symbols, with a warning that artwork and frame data are not read.

Not read: drawings, keyframe contents, text, tweens, the content of sounds and bitmaps, scripts, fonts, library
folders and scene names. Layer metadata is covered by synthetic parser tests; the existing real-file corpus
comparison checks settings and symbol types, not layer metadata. Checked settings include stage sizes 550x400 and
400x400, frame rates 5, 12 and 24, and white/black backgrounds; fractional frame rates and all color channel
orders are not confirmed. A document whose settings record is not where the checked files have it is refused with
what was found, not guessed.
`crates/io/flare-import/tests/legacy_corpus.rs` compares every file with a sibling `.swf` compiled from it;
`legacy_robust.rs` cuts a file at every length, damages it at random and builds cyclic and oversized containers.

## Import (XFL)

`flare import <source> <out.flare>` reads an XFL directory, an `.xfl` file or a folder's `DOMDocument.xml` (the folder is
used) or a zipped modern `.fla`, and writes a new project. It never overwrites, and the
result is an ordinary document. Input is untrusted: XML depth, element count and file sizes
are capped, DTDs are refused, file names cannot escape the document, and symlinks out of an
XFL folder are not followed. Legacy binary `.fla` imports its stage, library and recoverable
layer metadata, but not artwork or keyframe contents (next section).

Imported: stage size, frame rate (NTSC rates stay exact) and background; scenes; normal
layers with name, visibility and lock; keyframes and durations; symbol instances with their
matrix; solid fills and solid strokes of drawn shapes, including quadratic curves and
holes (edges are decoded and chained into contours per fill); the library, each symbol with its
Graphic, Movie Clip or Button type; layer folders (a layer in a folder points at it by index, and a hidden or locked
folder hides or locks what it holds); motion tweens between instances and shape tweens between shapes (with the ease, `acceleration` in XFL). A keyframe with several elements stays one span: the elements are kept together in the layer, in the order the file lists them (a tween on such a keyframe is the first element's and the others are held, with a note).

XFL linear gradients of two colors are imported as gradients, laid on the shape by the file's matrix (the matrix is in pixels, unlike the edges, and maps a square 32768 units wide; the numbers of a real file were checked against that) only if that puts a square about the shape's size on it; a radial gradient, one with more stops (the first and last are kept), or one that does not fit its shape is imported as the average of its first and last stop, with a warning. SWF import still takes a gradient's first stop. An instance's Color Effect (the `color/Color` element: brightness, tint, alpha or the eight
advanced values) is imported, a value beyond Animate's range brought into it with a note. Reported and not imported: bitmap fills, bitmaps, text, video, sound, frame scripts, filters,
blend modes, masks, guides, primitives, and
symbol runtime behaviour (a movie clip's own clock and a button's states keep their type but are not carried out, with a warning).
What is not imported is kept as source data (see Source preservation) and the file itself is kept
with the document, so that exporting an unchanged import writes the original back (see Source preservation).
Importing never touches the source: a file is only opened for reading, a folder is read into memory once and
imported from there, and nothing is created, renamed or deleted beside or inside it. The feature set has been
tested against fixtures written for these tests and, for the file-level guarantees, against every zipped `.fla` in
the vendored Ruffle suite; not against files from Animate.

## Export (XFL)

`flare export-xfl <project> <out>` writes an XFL folder (with the `.xfl` stub), or a
zipped `.fla` when `out` ends in `.fla`. It never overwrites, and the folder or archive
appears only once complete. Written: stage, frame rate, background, scenes, layers with
visibility and lock, frames and durations, instances with their matrix and motion tweens,
the library as Graphic symbols, and fills and strokes of shapes.

XFL edges hold only lines and quadratic curves, so cubic curves are approximated: each is
split into as many quadratic pieces as a published error bound requires to stay within
0.05 px, and the report says so. Also reported: gaps (written as empty frames), empty layers
(written with one empty frame), duplicate library names (renamed, since XFL needs unique
ones), a translucent background (written opaque) and invisible shapes (skipped). Names are
escaped and file names are made safe and unique.

Verification is round-trip only: exported files re-import with `flare-import` to the same
structure, identical pixels for straight edges and close pixels for curves. Whether Adobe
Animate opens them is untested. Unknown data is preserved as described in Source preservation.

A project imported from a `.fla` or an XFL folder exports as the original while it is unchanged, and keeps every
original file it did not touch once it is edited. The output says which (`Output::lossless`, printed by
`flare export-xfl` and the MCP tool as `lossless: {exact, reason}`).

## Publishing (SWF)

`flare publish-swf <project> <out.swf>` writes a SWF (zlib-compressed unless
`--no-compress`). It never overwrites, and the file appears only when complete. A SWF has
one timeline of characters and placements, so publishing keeps what a SWF can hold and bakes
the rest, with the editor's own evaluator (`flare_eval::evaluate_level`, one timeline a level at
a time). Every symbol becomes a `DefineSprite`, defined once however many instances there are,
and every instance a placement of it; each layer has a depth of its own and only what changed
is written from one frame to the next. A sprite plays by its own clock, so each symbol is
published the way its playback says: a Movie Clip and a looping Graphic loop (starting at the
instance's first frame), a Graphic that plays once ends on a `stop()`, a Graphic that holds a
frame is a one-frame sprite, and a Button is a one-frame sprite showing its Up state
(reported). A new span of an instance is a new object, so the symbol starts again. A camera is applied to the scene's own placements (its view multiplies each one's matrix),
so the movie shows the camera's picture and the sprites stay as they are. Tweens are
baked into a position or a shape for each frame, hidden layers are left out, and scenes play
one after another (reported). Real Ruffle plays the result on the clocks Flare predicts
(`flare-ruffle`'s render test), and a small SWF player in `flare-publish`'s tests checks the
same for every kind of symbol. Buttons that react to the pointer (`DefineButton2`) and shape
tweens kept as morphs (`DefineMorphShape`) are not written yet.

Each distinct shape becomes one `DefineShape4`, defined the first time it appears. SWF
shapes hold only lines and quadratic curves, so cubics are approximated within 0.05 px. Which
side of a contour is filled is decided from the geometry (probing both sides with a winding
test), so holes work whichever way the contours are wound; closed contours get an explicit
closing edge so strokes have all their sides. Limits are reported or refused: at most 65,535
frames, stage at most 8,191 px, frame rate capped at 255, background transparency dropped.

### Test Movie

Test Movie plays the published SWF in an *external* Ruffle process (Control > Test Movie,
or `flare test-movie <project>`). Running a foreign player is a trust boundary, so it is
kept at arm's length: the SWF is written to a private temporary directory, the player is
started directly with exactly one argument and never through a shell, its standard streams
are closed, and stopping or dropping the movie kills the player and removes the files. Ruffle
is found through `FLARE_RUFFLE`, then `ruffle` on `PATH`; if it is missing the app says how to
install it. Nothing here makes a hostile SWF safe: that is the player's job.

This is tested with a stand-in player (a script that records its arguments and the file it
received), including a path full of shell syntax and a mutation that routes the launch through
a shell. It has also been run against a real Ruffle: `scripts/build_ruffle.sh` builds Ruffle's desktop
player from the pinned checkout (about 3 minutes, 1.4 GB, release mode), and an ignored test
(`cargo test -p flare-ruffle --test real_player -- --ignored`, with `FLARE_RUFFLE` set) has
Test Movie open a published movie in it and checks the player is still running four seconds
later and is stopped and cleaned up on request. That shows the movie loads and plays; what it
sounds and looks like on screen is still for a person to judge. Shipping a player with the app
is a packaging decision not made yet: today it is found through `FLARE_RUFFLE` or `PATH`.

What Ruffle *draws* for our files is checked separately. Ruffle is pinned as a git submodule at
`third_party/ruffle` (a shallow checkout; `cargo` loads the whole of Ruffle's workspace, so it is not sparse), and with the
`render-check` feature `flare-ruffle` builds Ruffle's own `exporter` and its tests have Ruffle
render a published SWF on the GPU and compare the picture with Flare's own render of the same
frame: solid shapes, a gradient and a mask. It is off by default, because it adds Ruffle's
dependency tree (about 1.5 minutes and 2 GB of build output on top of a warm build) and needs
Java (Ruffle compiles its ActionScript library with Adobe's `asc.jar`) and a GPU adapter, so CI
does not run it: `cargo test -p flare-ruffle --features render-check`. Ruffle's source is used
unmodified under its MIT/Apache-2.0 licence, not copied or stripped.

Ruffle also runs *inside* the app, with `flare-ruffle`'s `embedded` feature: `EmbeddedMovie` builds
Ruffle's own core and wgpu renderer over a movie held in memory, on a `wgpu` device it is given
(the app's own, so the picture stays on the GPU as a texture), advances it by the time that
passed, and plays its sound through Ruffle's CPAL backend (or any backend a test injects). A
panic inside the foreign engine is caught and marks the movie failed instead of ending the
editor. Tests play published movies for real: a two-frame movie shows its second frame only after
a frame's time has passed and holds still when paused, a non-SWF is refused, and the sound a
published movie carries comes out of Ruffle's mixer (a movie with no cue is exactly silent).
Ruffle's first tick only loads the movie; the first frame follows once a frame's time has passed.

The desktop app uses it by default (its `ruffle` feature, on unless built with
`--no-default-features`, which falls back to an external Ruffle): Test Movie publishes the SWF on
a thread (`jobs::publish_movie`), and when the bytes come back `MovieViewport` opens an
operating-system window of its own, titled "Test Movie", opened at the picture's own size when the screen has room (most of the screen at most), as a second viewport of the editor's egui
context and wgpu painter. `MovieWindow` starts an `EmbeddedMovie` on the editor's own wgpu
device, registers its texture with that painter's renderer, and draws it: the picture fills the
window (shrunk to fit, never enlarged), and under it is a bar with a clock and the frame at the
left, one box in the middle (Restart, Pause/Play, Step one frame while paused, a playback speed
drop-down of 0.25x, 0.5x, 1x and 2x, a loop switch, and a sound switch) and Close at the right. Sound plays at
normal speed only, so it is off at the other speeds. The clock is real time, capped at 100 ms a
frame so a stall does not make the movie race; the texture is freed after the window
closes; sound goes to the default output device. A test shows Ruffle drawing on a device made
with wgpu's default limits, as the editor's is. Another paints the window with egui's own renderer into an off-screen texture and counts the movie's pixels in it: every one of a 120 x 90 picture. It failed at first, when the window showed nothing at all: Ruffle replaces its render texture when the player sets its viewport, and the handle taken before that was a picture nothing drew into. The window shares the editor's egui context as a second viewport, which egui forgets at the end of every editor frame unless that frame declares it (`keep_viewport`) and the context says it has real windows (`set_embed_viewports(false)`): without both, no control could be clicked. A GPU test clicks the controls with editor frames in between, and shows that it fails without the declaration. The window's contents have been looked at only as that
off-screen picture, and opening, closing and the editor drawing on afterwards are exercised by the scripted run (`scripts/gui_tests.sh`), which looks at no pixels; the movie gets no mouse or keyboard input yet (published movies have no scripting).
Tests that need a GPU adapter are ignored in the ordinary run and are run by `scripts/gpu_tests.sh`; `scripts/gui_tests.sh` runs the real app through opening and closing the window.

Encoding uses the `swf` crate from the Ruffle project (MIT/Apache-2.0). Tests parse the output
back with that crate's reader, play the display list, rebuild shapes from the decoded records
and compare renders with the document, and check fill sides against SWF's own definition (a
style belongs to one side of each edge). That is real evidence the file is well-formed and
says what we meant. Ruffle has drawn the frames of the render-check movies (above); sound,
playback over time and Flash Player have not been checked.
## Saving and opening by format

The format of a document file is decided by its name, in one place: `flare-runtime`'s `document_file` module
(`FileFormat::of_path`, `resolve_save_path`, `xfl_folder`, `load`, `save`). Every surface calls it, so they agree.

- `FileFormat` is `Fla`, `Xfl` or `Flare` by the last extension in any case (`DOMDocument.xml` names `Xfl`). Save As
  uses `resolve_save_path`, which keeps a name that says a format and otherwise appends `.fla`. An existing path that
  is saved again is written by what its ending says; an unknown ending is a project, as before.
- `load(path)` reads a `.flare` with `flare-storage` and an Animate file or folder with `flare-import`, and says
  whether the document is `backed` by the file: a project always, a `.fla` or `.xfl` only when the import kept the
  original of that kind (`saves_in_place`). A movie, a pre-CS5 `.fla` and a file over the cap are not backed, so they
  open as unsaved imports and a Save asks for a name instead of replacing them with a rebuilt copy. An XFL folder
  opens as its stub.
- `save(document, path)` writes `.flare` with `flare_storage::save`, `.fla` with `flare_export::replace_fla` and `.xfl`
  with `flare_export::replace_directory`. Both replacing writers build the new file or folder beside the target
  and swap it in (a folder is moved aside and moved back if the swap fails), refuse a read-only file, and replace a
  folder only when it holds a `DOMDocument.xml`. The result carries the path actually written (for `.xfl`, the stub
  inside the folder) and an `ExportSummary` made from the export's `Output`: the `lossless` verdict, how many files,
  which Flare rebuilt, how many were carried, and every diagnostic. A pre-CS5 `.fla` at the target and a `.swf` target
  are refused.
- The workspace keeps `path` as the file the document lives in, whatever its format. `IoJob::Open` and `IoJob::Save`
  go through `load` and `save`, so open, Revert, Save, Save As and the close prompt's Save all follow the format, off
  the UI thread. A failed save leaves the document unsaved; a finished one clears it, drops the recovery file, records the
  path in Recent and shows the summary through translated messages (`msg-saved-*`).
- `flare-cli` and `flare-mcp` open projects with `load` and write edits back with `save`, so every command that
  takes a project path works on a `.fla` or `.xfl` and an editing command writes back to it; `flare convert` and the MCP
  `save_as` are Save As. A file that is not backed is refused for in-place edits.

## Source preservation

Data Flare cannot edit is kept, not dropped, at two levels: the whole source file (below), and element by element.

### The source file

An import keeps what it read as the document's `Origin` (`flare-document`): the bytes of a `.fla` or `.swf`, or every
file and empty folder of an XFL folder (at most 256 MiB and 50,000 files; beyond that the import succeeds without a
source and says so in a diagnostic, and an export of it says it is rebuilt). With it goes a fingerprint of the
document the import made (`flare_storage::fingerprint`: a BLAKE3 over the records the project file stores, split into
"everything but the symbols" and one part for each symbol). The source rides along with every edit, undo step, save
and reload. It is what exports use:

- Unchanged (the fingerprint is the baseline again; undoing an edit counts): `.fla` to `.fla` is the original file
  byte for byte; a folder to a folder is every file and empty folder byte for byte; a `.fla` to a folder, or a folder to a
  `.fla`, has every entry identical but is a new container; a SWF import published as SWF is the original file.
- Edited: `DOMDocument.xml` is rebuilt unless only symbols changed, each library item is rebuilt unless it was not
  touched, and every other file in the source (bitmaps, sounds, `bin/`, publish settings, metadata, anything unknown)
  is written byte for byte, in the original order. Library files of deleted or renamed symbols are not written, and
  entries that cannot be read back out of the archive are left out, and both are reported.
- A movie imported from a SWF has no XFL to write back; an XFL export of it is rebuilt and says so. An edited SWF
  import is published by `flare-publish` as for any document.

Saving writes these exports over the file the document lives in (see Saving and opening by format).

Not kept: modification times and permissions of a folder's files; a folder containing a symbolic link (nothing is
followed out of it) or more than the limits; a legacy binary `.fla` (only stage, library and recoverable layer
metadata are imported).

### Elements

An `Attachment` is opaque source text (for XFL,
one XML element) tied to a stable entity ID (the document, a scene, a symbol or a layer),
with a placement saying where it belongs and a BLAKE3 digest of its content. Attachments
travel with the document: edits carry them through, undo and redo restore them, projects
save them, and XFL export writes them back where they came from.

What is kept on XFL import: unsupported elements inside a keyframe (text, bitmaps, video,
primitives), keyframe extras (frame scripts, sounds), whole layers that were skipped (masks,
guides, cameras), document-level data (media, fonts, publish settings) and
symbol-level data. Kept layers return to their original index among the layers.

The policy is deliberately honest rather than clever:

- Deleting the layer, scene or symbol an attachment hangs off deletes the attachment with
  it. Frame-level data remembers the keyframe it came from; if edits remove that keyframe,
  export reports it could not be placed and does not write it, instead of guessing.
- Attachment text is untrusted. It is size-capped (1 MiB each, 10,000 per document), checked
  against its digest on load, and on export must be exactly one well-formed element with no
  DTD or processing instruction, otherwise it is reported and skipped.
- Limits to know about: preservation is element-level, so an unsupported *part* of a supported
  element (a gradient in a shape, a filter on an instance) is still lost; kept elements are
  written after Flare's own in their keyframe, so their stacking relative to them can change;
  masks and their relationships to masked layers are kept as layers but not as semantics;
  a bitmap file is carried only through the source file above (so a project with no source, or an export to
  another format, has references to bitmaps that dangle); and kept
  data has only been checked by round-tripping through our own importer, not by Adobe Animate.

## Frontends

`flare` commands: `new`, `info`, `set-stage`, `add-symbol`, `draw-rect`, `brush`, `add-layer`, `camera`, `bone`, `bones`, `mannequin`,
`layer`, `place`, `frame`, `eval`, `export`, `export-frames`, `inspect`, `rate`.

Inside `flare-animate`, `Workspace` is the one object the window talks to, and its topics are modules
under `workspace/` (layers, selection, timeline, files, tabs, and so on; one module per panel under
`panels/`). Its settings and working state are grouped by concern in `workspace/groups.rs` (the
Text tool, paint, what the stage displays, open windows, autosave and recovery, sound) instead of
being separate fields.

`flare-desktop` is a dock of panels: the stage (rendered by the same pipeline), a timeline with scrubbing
and playback at the document frame rate, a library, and tools: Select/Move, Rectangle,
Ellipse, Line, Pen and Text (click for corners, drag for smooth handles, click the first point or
press Enter to finish, Backspace to remove a point, Esc to cancel), with fill and outline
settings. The stage zooms (pinch, Ctrl/Cmd+scroll or the View menu, about the cursor)
and pans (scroll or middle-drag), and its view turns (the Rotation tool): `flare_ui::view::StageView`
maps screen to stage through its zoom, pan and turn, about the panel's center. egui's layer
transforms cannot rotate, so the stage is painted upright and `flare_ui::view::turn::turn_painted`
then turns every shape painted for it in the paint list (a rectangle gains an angle, text turns
with its glyphs, a mesh such as the stage picture has its corners turned); the rulers and the
pointer are painted after that and stay square to the screen. Every point read from the screen is
turned back by the same view before a tool sees it, so no tool knows about the turn, and the stage
picture is rendered for the box around the turned panel. The turn is a view and is never saved
in the document. A layer can be made a mask for the layer directly below it (Modify > Timeline): the mask is never drawn, and the layer below shows only where the mask has shapes (the union of its shapes at that frame; overlapping shapes of opposite winding cut holes). Masked artwork can only be picked where it shows. XFL export writes real mask layers; XFL import still keeps masks as preserved source data, and SWF publishing reports that masks are not written. Sounds: File > Import Sound reads and decodes a file on a worker, keeps the original file in the project (the document shares it, so snapshots stay cheap), and puts a cue at the playhead on a new layer. A cue plays its sound from its frame while the timeline plays; sounds start with playback, again when the loop wraps or the playhead jumps back, and stop on pause. Cues move with their frames when frames are inserted or removed, and deleting a layer removes sounds nothing else plays. XFL export and SWF publishing report that sounds are not written. The Text tool opens a small editor where you click; Place (Ctrl/Cmd+Enter) turns the text into a filled shape in the active layer's keyframe, in the chosen font family and size, with the font work done on a worker. Shift-click on timeline cells selects frames of a layer; Copy Frames and Paste Frames (Ctrl/Cmd+Alt+C, V, or the plain Copy and Paste keys after a click in the timeline) copy them and paste them from the playhead, replacing what is there, and dragging them moves them (`frames::place_frames`; Alt copies). Shift-click builds a multi-selection that moves and deletes together (other
commands act on the first selected span). Duplicate (Cmd/Ctrl+D) copies the selection into the same keyframes nudged aside (onto a new layer only where the keyframe tweens); Copy and Paste (Cmd/Ctrl+C, V) remember the selection and paste it
centered on the stage at the current frame on new layers; Paste in Place (Edit menu) puts it back where it was. Pasted after a click in the timeline, or by Paste in Place with frames selected, it goes onto every selected frame in place (`clipboard::paste_into_frames`: a keyframe held from before the run is split at its first frame, one running past its end keeps its length so the frames after are not made keyframes, frames with none get a blank keyframe, then each keyframe of the run takes a copy with its own identities, one batch); `flare frame copy-drawing` and the MCP `frame_operation` `copy_drawing` do the same from what one frame shows (`clipboard::copy_frame`). An instance whose symbol is missing from the document is refused. The Modify menu flips, rotates by 90 degrees and scales the selection about its
center. Eight handles on the
selection's bounds scale it by dragging (Shift keeps proportions); dragging a corner's round rotate knob, or just outside a
corner, rotates it about its center (Shift snaps to 15 degrees); Alt-dragging an edge handle skews
it. A press anywhere inside the frame moves the selection, as in Animate, so a thin line need not
be hit on its ink (a press on another shape picks that one instead). The pointer shows what a
press would do and keeps it for the drag: a diagonal resize at the corners, a horizontal or
vertical one at the edges (along the edge with Alt, for a skew), a move inside, and a turning
mark beside the arrow where it rotates; `flare_tools::free_transform::grab_at` answers both the
pointer and the press, so they cannot disagree. The selection moves, scales, turns and shears
on the stage while the drag is held, and the release makes it one undo step. A motion-tweened instance cannot be skewed or mirrored, because a tween only interpolates
scale, rotation and translation. It supports undo/redo, Delete, Convert to
Symbol, editing symbols in place, motion tweens (a change part of the way along a motion tween
starts a keyframe there, `free_transform::own_held`), layer management and the frame shortcuts
F5/F6/F7 (with Shift for the inverse). Dragging a span in the timeline moves it, dragging its right edge resizes it; neither may overlap another span. The timeline zooms (buttons, pinch or
Ctrl/Cmd+scroll) and scrolls sideways. On macOS the menu bar is native (muda); everywhere
else it is drawn in the window. See [decisions/UI-STACK.md](decisions/UI-STACK.md).

## Known gaps

- Gradients and bitmap fills are basic: no gradient angle (a straight gradient runs horizontally or vertically), no focal point, no linear-RGB interpolation, no Gradient Transform tool, and the drawing tools paint new shapes with a gradient but not with a picture (a picture fill is set on the selected shape). The eyedropper takes a picture fill's flat colour. XFL export writes a gradient or a picture fill as its flat colour; XFL import keeps two-color linear gradients and averages radial ones and ones with more stops; SWF publishing writes linear and radial gradients with their stops and spread, and a picture fill as its flat colour; HTML5 pages paint a gradient's reflect or repeat spread as pad (a canvas gradient has only pad). Text is converted to shapes when it is placed, so it cannot be edited as text afterwards, and there is no rich text, text on a path or per-character styling.
- XFL import covers a defined subset (see Import) and keeps the rest as source data (see Source preservation); XFL export and SWF publishing are verified only against our own importer and Ruffle's parser, never against Animate or a player.
- No detachable panels.
- Undo history is not persisted, and recovery covers one document at a time.
- Pen pressure, IME and accessibility are untested. The desktop window and the native macOS
  menu have been built and launched but not exercised by hand; the menu's enabled-state and
  labelling logic is covered by tests, the AppKit integration is not.

## Tweening (`flare-tween`)

`flare-tween` (foundation) is the interpolation library: the interpolation families and easing
(`Interpolation` x `Easing`, with `Params` for Back's overshoot and Elastic's amplitude and period),
cubic-bezier keyframe handles (`HandleKind`: Auto, AutoClamped, Vector, Aligned, Free) solved by
`Curve::new` and evaluated by bisection on the bezier's time coordinate, the extrapolation modes
(`Extrapolation`: Constant, Linear, Cyclic, CyclicOffset), and `interpolate_sequence`, which makes the
in-between of two stroke point lists (equal counts lerp; different counts are resampled by arc length
to the larger count; `flip` reverses the second stroke). Every input is bounded (`MAX_KEYS`,
`MAX_POINTS`, parameter limits) and refused with a typed `TweenError` rather than producing NaN or
infinity.

The same crate holds the classical raster inbetweener (`flare_tween::raster`): two RGBA rasters
(straight alpha, byte slices, no document types) become the pictures between them. Each direction's
flow is a coarse-to-fine Lucas-Kanade estimate on premultiplied luminance (`levels`, `iterations` and
`window`, all bounded); a pixel is visible only when its forward and backward offsets agree and its
colour matches its partner's, so a vanishing shape does not ghost; a frame is both pictures warped
along the flow, splatted with premultiplied colour and weighted `1 - t` and `t`, then unpremultiplied.
`Inbetweener::new` estimates once and `frame(t)` costs one warp, with `frame(0)` and `frame(1)` the
two pictures exactly. Sizes are bounded (`MAX_SIDE`, `MAX_PIXELS`). `flare_tools::tween::bitmap_inbetweens`
picks the two bitmap keyframes of a document; the CLI and MCP write the frames as PNG files. There is no
learned model in it.

Provenance: clean-room. The code follows the feature descriptions and standard easing formulas. No
Blender source was opened or copied. The behaviour the names promise is tested directly (exact
endpoints, monotone families, handle continuity, extrapolation values, refusal of bad input).

A span's `SpanInterp` (see Evaluation and rendering) is set from Properties and the Motion Editor
on the desktop and in the browser, `flare tween` and the MCP tools; a span without one keeps the
Animate-style Ease in `flare-eval` (`eased`). Not wired yet: per-property graphs over a whole
`Curve`, which has no document model. See the rows in [SURFACES.md](SURFACES.md) and the plan in
[ROADMAP.md](ROADMAP.md).

## The reference mannequin

A 3D figure to draw from, as Clip Studio's drawing figures are, and not a 3D editor: one body
built in code, one light, and no file of its own beyond a small JSON form. `flare-mannequin` keeps
it as data (a `Body`, `Proportions`, a `Pose` of seventeen joints' bend, twist and side angles
plus a lift, and a `View` of yaw, pitch and field of view). A joint's angles twist about the bone
first, then bend, then swing sideways, so a twist never moves where a bone points; the right
side's twist and swing are mirrored, so one set of limits and presets serves both sides and Mirror
is a swap. Reading a turned frame back into angles tries both solutions of the decomposition and
keeps the one inside the limits, so an arm raised overhead does not flip.

The body is one surface (`shape.rs`, `skin.rs`): tubes of cross-sections for the torso, neck,
head, arms, legs, hands with fingers, feet and a woman's chest, from tables for each build drawn
from the eight-heads figure of life drawing and scaled by the proportions, laid along the skeleton
at rest. Each point is moved by up to two joints in shares, so a knee or an elbow bends as one
surface; overlapping tubes join where the depth buffer meets them. A point shared by a joint and
the joint it hangs from is turned that share of the way about the joint, along the arc, rather
than set between the two places each would take it (linear blend skinning), which cuts the
corner and folds a raised shoulder or a deep knee flat. The shoulder is the deltoid capping the
top of the arm, shared with the chest so a raised arm stays joined, under a trapezius that slopes
from the neck; the cap of an arm or a leg takes its share of the swing but all of the twist, so a
twisted arm turns its cap whole instead of winding it into a fold. Each
point also carries where it is on the guide lines round and along the body. `render.rs` and
`raster.rs` are a small software renderer: the triangles are filled into samples with a depth
buffer, lit per corner from the upper left in front of the camera, with the guide lines drawn per
sample from those coordinates (the lines down the middle of the front and back in orange), an
outline where the body ends or a nearer part stands in front of a further one, and the shadow of
every triangle cast straight onto the floor. Small pictures are made at twice the size and brought
down. Each pixel keeps the joint whose part it shows, so a press picks what is seen. The camera
looks at a focus carried by the `Placement`, the middle of where the figure stands unless the
view moved it, and stays there, so a lifted or lowered body is seen to move over a still floor.

Moving round it (`camera.rs`): a `Camera` is the panel's focus and zoom; the turn is the figure's
`View` (with `View::facing` for a side seen square on). A slide moves the focus across the plane
through it that faces the camera; a zoom toward the pointer zooms, then slides the focus so the
point that was under the pointer on that plane is again; framing looks at the middle of the
posed joints (taking in the crown and the floor), zooms so the drawn figure fills most of the
view, and puts its box in the middle (three rounds, as a slide is exact only on the focus plane
under perspective). A picture, a placed figure and the command line keep the default focus.

Finding the person (`flare-pose`): MoveNet SinglePose Lightning looks at a square of 192 by 192
pixels and answers with seventeen points (nose, eyes, ears, shoulders, elbows, wrists, hips, knees
and ankles, the person's left before their right) and how sure it is of each. The square is
sampled from the picture with up to four by four samples a pixel, a see-through pixel against
black. The first look is the whole picture in the middle of a square; the next is round the
points it found, with room for the body (half again the points' extent, and at least four torsos
round the hips, since a far look bunches its points), and another after that while each is surer
than the last, at most three looks. A point less sure than 0.3 is not marked; a look less sure
than 0.3 of the body on the whole, or without both shoulders and both hips, found no one. The head's
mark is the middle of the face points seen, the neck's 18 percent of the way from the shoulders'
middle to the head (the figure's own proportion). The network is MoveNet's full-precision ONNX
conversion (9.4 MB, in every build that has the panel): the half-precision and eight-bit ones give
wrong points under RTen. A look takes about 10 ms, a picture 35 to 55 ms in a release build.

Copying a pose from a picture (`reference.rs`, `copy.rs`): `Marks` hold fourteen points on a
picture in its own pixels (the middle of the head, the neck between the collarbones, shoulders,
elbows, wrists, hips, knees and ankles) and, for each, whether it is nearer the viewer than the
part it hangs from (`Depth`: auto, nearer, farther); a `Board` is where the picture stands in the
figure's space, upright and facing the front. `Mannequin::copy_pose` reads the picture as the
figure seen square from the front, flat: the scale is the smallest at which no long bone (torso,
arms, legs) is longer than the figure's, and each line between marks gets back the depth its
length lost (Pythagoras against the figure's own length). Up to `LEAN_SLACK` (25 degrees) of
seeming lean is taken as none and the rest stretched to a quarter turn, unless the mark's depth was
given: a person is not built as the figure is and a mark found in a photograph is a little off, and
without the slack a standing person came back leaning by a quarter turn. An elbow or knee bent
less than 15 degrees does not turn its limb about the upper bone, whose plane it cannot tell.
Which way it leans is the mark's
`Depth`, or else both ways are tried: the hips, the line up to the neck and the shoulders together
(up to eight ways), then the neck and each limb on its own (up to four ways each), each posed and
measured by how far its parts miss their lines; the best is kept, the one nearest the pose the
figure had when two are as good. Posing goes from the hips out: the hips and the neck line give
the whole figure's frame, the shoulders against them turn the waist and chest half each; each limb
swings its upper bone onto its line, bends its elbow or knee to the angle between its two lines and
turns about the upper bone until the lower lies on its line, every joint through the same limits.
Then the lowest marked foot is put on the floor. It returns a `Fit` (where the hips are in the
picture and in the figure's space, and the scale), from which `Board::fitted` moves the picture so
the figure stands over the person. Parts without marks keep their pose; the hands, feet and head
are not turned. A copy takes about 23 microseconds in a release build.

Posing (`grab.rs`, `rings.rs`, `manipulate.rs`): a part taken hold of follows the pointer at the
depth it was taken. A hand, forearm, foot or shin is a two-bone reach of the hand or foot (the law
of cosines for the elbow or knee, which bends only its own way, then the smallest swing of the
shoulder or hip onto the point, at most eight rounds). An upper arm, thigh, the waist, chest, neck
or head swings about its joint so its far end lands where the line of sight under the pointer
meets the sphere it can reach, nearer the side it was on. The hips move the whole body. After
each step the pinned hands and feet reach back to where they were. A ring turns one joint about
one of its three axes by the distance the pointer went along it.

The workspace keeps the figure outside the document (`workspace/mannequin.rs`): the Mannequin panel
poses it, the stage can show it see-through over the artwork without it ever being in the document
or an export, and the figure is kept with the preferences. Each picture on screen is made again
only when the figure, the view or its size changes. A picture to pose from
(`workspace/mannequin_reference.rs`) is read by `flare_import::read_still` on a thread of its own
(inline in the browser and in tests), kept at most 2048 pixels a side, and the person in it found
on the same thread (`flare_pose::find_pose`); the figure takes the pose found as soon as it
arrives (`copy_pose`), turned to face the picture, and the marks found stay to be corrected. With
no one found the marks start on the figure's joints. The picture is drawn behind the figure
as a mesh of eight by eight squares projected through the view, so it turns with the figure; its
marks are dragged on it through `Board::under` (where the line of sight meets the picture). It is
not in the document, the preferences or an export. Place on a Layer is
`flare_tools::mannequin::place`: one batch that adds the shaded picture to the bitmap library and
a layer at the top of the scene showing it, drawn at half opacity while editing, in a keyframe
from the playhead to the end of the scene, at two pixels to a stage unit.
`flare_tools::mannequin::place_onto` puts it on an existing layer instead: into the keyframe at
the frame through `ops::place_contents` (the drawing tools' rules for which layers take art), or
as a keyframe of its own there, cutting short the one shown at that frame. A picture the library
already has (the same pose placed again) is shown rather than added twice. The workspace then
selects it with Free Transform, and the Selection tools pick a bitmap where no shape is
(`Workspace::pick`), so it is moved, scaled and turned like any picture. That layer is ordinary
artwork and is exported unless it is hidden or deleted. `flare mannequin` and the MCP
tools `list_mannequin`, `picture_mannequin` and `place_mannequin` call the same functions, and
take marks (`--marks`, `marks`) or a picture to find the pose in (`--picture`, `picture`, through
`flare_pose::find_pose_in_file`, which looks at it at most 1024 pixels a side) and a side to see it
from (`--facing`, `facing`) through `Request`; a copied pose is seen from the front unless a view is
asked for. `flare mannequin marks` prints the marks found in a `--picture`, or where the figure's
joints lie on a picture of a given size.

## A video to draw over

A video is brought into an open document in three steps, each in the layer it belongs to.
`flare_ffmpeg::probe` asks ffprobe for the first stream's size and rate, the container's length
and the turn a player gives it (a phone movie stored on its side has its sides swapped, as ffmpeg
turns its pictures upright when it reads them). `flare_tools::video::plan` is pure: from that and
the person's choices (pictures a second, the most seconds, the longest side, the opacity) it says
how many pictures are read, their size and bytes, how long they last at the document's rate and at
what speed against the video, and whether they fit in the room the document has left for
pictures (4096 bitmaps and 1 GiB, `MAX_BITMAPS`, `MAX_TOTAL_BITMAP_BYTES`), with the longest
length and the largest size that would. `flare_ffmpeg::read_frames` then runs ffmpeg with
`fps=n/d,scale=w:h` and reads its raw RGBA output a picture at a time (`run::stream`), handing
each over as it arrives, so memory is what the plan said and a caller can stop it; the reading
is refused before ffmpeg runs when the plan does not fit. `flare_tools::video::place` makes one
batch: each distinct picture into the library once (a repeat is shown again and held), a Graphic
symbol with one keyframe per run of a picture, and a new layer at the bottom of the scene with one
instance of it, Play Once, scaled to fit the stage and centred, at the opacity chosen as the
layer's view opacity. Because the pictures are one symbol, the instance is what is moved, scaled
or turned, and every picture follows. A symbol of pictures has their box (`symbol_bounds`), and a
picture inside a symbol is picked by its rectangle (`selection::picture_at`), so the instance is
selected and transformed like a picture on a layer. The desktop app probes and reads on a worker
of its own (`VideoJob`, the progress shared through `VideoProgress`) and applies the batch on the
UI thread; `flare video-import` and the MCP `import_video` call `flare_import::import_video`. Tests
read through stand-in shell scripts in place of ffprobe and ffmpeg (`Runtime::use_video_tools`,
`FlareServer::with_video_tools`), so the wiring is checked where ffmpeg is not installed; the real
ffmpeg is exercised by `flare-ffmpeg`'s own tests where it is.

`flare_tools::video::place` takes a `Destination`: the stage, as above, or the Library only, where
the batch adds the pictures and the symbol and no layer. Either way the symbol is marked as a
video (`Symbol::video`, a `VideoSource` of the file's name and the pictures taken a second). The
mark adds nothing to draw; it is how the Library tells a video from other symbols and the
timeline draws its keyframes as a clip. It is saved as an optional field of the symbol's record,
left out for every other symbol, so other symbols are written and fingerprinted as before and a
build that does not know the field opens the video as a plain Graphic (no schema change).

## Media in the Library

`flare_editor::media` is the Library's Media section for every surface. `assets` lists the videos
(the marked symbols, with their size from the first picture, their frames, file and rate, and the
bytes of their pictures counted once) and the images (bitmaps no video shows), and `find` takes a
name or an id as typed. `add_image` makes the command that adds a decoded picture, keeping one the
library already has instead of adding it twice (a duplicate bitmap is refused by the commands), and
refuses past `MAX_BITMAPS` or the room for pictures. `place` puts an asset on a `Track` from a frame:
a layer, where the clip replaces the frames it covers through the same `frames::cleared` a dragged
keyframe uses, or a new layer at the bottom of the scene, shown whole. A video
is an instance of its symbol, Play Once, one frame per picture; a picture is a bitmap instance to
the end of the scene and at least a second; both are fitted to the stage and centred. Locked,
folder, camera, reference and raster layers are refused (`takes_clips` is the same test, for the
timeline's red outline). `trim_start` moves a keyframe's start and keeps its end, and moves the
first frame of each instance in it by as much, so a video's pictures stay on their frames; `trim`
does that and a new end (`frames::resize_span`) in one batch. `remove` takes out a picture, or a
video with the pictures no other symbol or scene shows, and refuses while any timeline shows it.
`timeline_view::clip_of` says when a keyframe is a clip (one element, a video's instance or a
picture) and its name, and `clip_color` its bar's color. `remove` takes a video's sound out with
it unless a cue or another video plays it.

Sounds are the Media section's third kind (`AssetId::Sound`): every sound no video owns, its
length in frames at the document's rate. `add_sound` adds a decoded one (`flare_runtime::
decode_sound` for the command line and the MCP server; the desktop's audio worker), `place` starts
it with a cue on a layer (any but a locked one, a folder or the camera, `takes_sound`; another cue
on that frame is refused) or on a new layer, and `remove` refuses while a cue plays it. Moving on
the timeline is shared too: `move_cue` moves a cue along its layer, onto another or onto a new one
in one batch; `move_to_new_layer` moves a keyframe onto a new layer at the bottom, out of its old
one first so no element is ever in two places; `move_on_timeline` picks between them and
`frames::drop_span`, for `flare media move` and the MCP server's `move_clip`. The desktop's
timeline drives the same with the pointer (`workspace/timeline_free_drag.rs`): a press on a sound's
bar where no keyframe is holds it (`Grab::Cue`), and the empty row under the layers takes a held
keyframe or sound onto a new layer. A video's layer is opaque when made: footage is shown whole,
and the layer's view opacity is there to trace over it.

A video's sound is the video's, not a layer's: `VideoSource::sound` names one of the document's
sounds (validated like a cue's, `Diagnostic::DanglingVideoSound`, and kept in the `.flare` file as
an optional id on the video's mark, so older files and fingerprints are unchanged), and
`Document::clip_sounds` derives, for a timeline, every clip of such a video with the frame it
starts on, how long it lasts and how far into the sound its first frame is (its instance's first
frame over the video's rate). `ClipSound::heard_from` says what to play from any frame. Nothing is
stored per clip, so moving, trimming or splitting a clip cannot leave its sound behind. Editor
playback and scrubbing (`workspace/sound.rs`) and the movie's sound track (`flare_video::audio`)
read it beside the cues; a clip inside a symbol, one frozen on a single frame and one played
backwards are silent. On import `flare_ffmpeg::read_sound_with` reads the first sound stream, as
long as the pictures, as FLAC (lossless, an encoder every ffmpeg has, and one `flare-audio`
decodes), bounded by `MAX_SOUND_BYTES`; `flare_import::read_soundtrack_with` skips it when the
pictures' rate changes the video's speed, and `flare_tools::video::place` decodes it to check it
and adds it with the symbol in the same batch, or reports why it was left out (`SoundOutcome`),
never failing the pictures for it. The desktop and the browser read a picture
with `flare_import::read_still` on a thread of their own (inline in tests); `flare media` and the
MCP server's `list_media`, `import_media`, `place_media`, `trim_clip` and `remove_media` call the
same functions. Bringing a picture straight onto the timeline (File > Import > Import Image,
Import to Stage, `flare media import --frame`, `import_media` with `frame`) is
`media::add_and_place`: the placing is worked out on the document the import makes, and the
import's commands and the placing's go in one batch, so one undo takes both back and a refused
place brings nothing in.

## Symbols and rigging

**Symbol kinds.** A symbol is a Graphic, a Movie Clip or a Button (`SymbolKind`). The frame an instance shows is one pure function, `flare_eval::symbol_frame(kind, playback, elapsed, length)`: a Graphic is slaved to the parent playhead and follows the instance's `Playback` (Loop, Play Once, Single Frame, Loop Reverse, Play Once Reverse, plus a first frame that is clamped into the symbol); a Movie Clip runs its own clock whatever the parent does; a Button holds its Up frame. The result is always below `length` (0 for an empty symbol) and nothing loops unbounded. A published SWF has no backwards clock, so a reverse mode is a sprite holding the frames in the order they are shown. `Command::SetInstancePlayback` changes an instance's playback and keeps the span's timing and tween. Per-instance filters, blend mode, cache-as-bitmap, instance names and 9-slice grids are not in the model yet (ROADMAP).

**Rigs (`flare-rig`, foundation).** A `Rig` belongs to one symbol: bones in parent-before-child order (acyclic by construction, at most 256), a rest angle, an optional angle limit and an optional target instance each; pose keys on the parent timeline (at most 4096) hold rotations, IK goals and a root offset, eased by `flare-tween` (`Interp`). `evaluate_rig(rig, frame)` is pure: blend the keys, clamp each rotation to its limit, run each IK goal, then forward kinematics to bone transforms. IK is a closed-form two-bone solve followed by cyclic coordinate descent (at most 64 sweeps), joint limits holding after every step, so an unreachable target clamps to the straight chain toward it. A Movie Clip rig has a free clock (`rig_symbol_frame` keeps its own frame) while the pose drives its children; a Graphic rig is frame-locked. Edits are `RigCommand`s applied to a copy by `Rig::apply`: a failing batch changes nothing and the old value is the undo step. The JSON form carries a `version` and defaults every later field, so older files load and newer ones are refused.

**Licences and sources.** OpenToonz (BSD-3-Clause, Copyright (c) DWANGO Co., Ltd. and contributors) was read for how its Plastic tool is organised (`toonz/sources/tnzext/plasticdeformer.cpp`, `plasticskeletondeformation.cpp`, `tnztools/plastictool*.cpp`, `toonzlib/skeleton.cpp`, `ikskeleton.cpp`). No OpenToonz code is ported; the solver here is Flare's own from textbook two-bone and CCD formulas. When mesh deformation is ported from `plasticdeformer.cpp`, its notice goes in the file and in docs/ENGINEERING.md's reference list.

**Not built yet** (each is a ROADMAP item): FABRIK, mesh-based deformation with skinning weights (the Plastic deformer), a weight-painting panel, an IK solver panel, motion paths, pegbar hooks, document-level rig storage and commands, and importing Moho or OpenToonz `.plastic` skeletons.
