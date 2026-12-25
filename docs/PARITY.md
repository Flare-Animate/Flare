# What the old code had, and what Flare does with it

A review of `original/` (the archived C++ project; never a dependency, never copied from). Each
idea is either already in Flare, planned, or deliberately left out. Flash test fixtures were the
first thing taken over and are in the importer and Flash adapter tests.

| Idea in `original/` | Flare |
| ------------------- | ----- |
| Flash/XFL/FLA import, real-file fixtures | Done: `flare-import`, fixtures under its tests |
| SWF publish | Done: `flare-publish`; sounds are written as uncompressed 16-bit audio at their cues, linear and radial gradients with their stops and spread as gradient fills, and masks of one shape as clip layers (masks of several shapes or inside masks are reported and left out); a picture fill is written as its flat colour and reported |
| Gradient fills (`original/` `flare/sources/flash/gradient.h`, `tflashgradientstyle.h`: linear and radial, stops with ratio, colour and alpha, spread pad/reflect/repeat, matrix placement, a focal point, RGB or linear-RGB interpolation) | Partly: linear and radial gradients with 2 to 15 stops in order of offset, colours with alpha, spread pad/reflect/repeat, in the shape's coordinates (`flare-document` `gradient.rs`); set on a selected shape with Apply gradient, and new shapes with the Gradient checkbox; kept by the project file (`FILL_SCHEMA_VERSION`), SVG, SWF, HTML5 and the CLI and MCP (`fill gradient`, `set_fill_gradient`). An angle other than horizontal or vertical lays a linear gradient across a selected shape (Angle slider, `flare fill gradient --angle`, `set_fill_gradient` `angle`); XFL import and export carry linear and radial gradients with their stops and spread. Not built: a focal point, linear-RGB interpolation, the Gradient Transform tool, an angle for new shapes the drawing tools paint, and XFL import of gradients with more than 15 stops (one colour). |
| Bitmap fills (`original/` `flare/sources/include/tflashgradientstyle.h`, `TFlashBitmapStyle`, with the smoothing flag of the library item and its matrix; `flashvector.cpp` `bitmapFillToLocal`) | Partly: a shape filled with a library bitmap, placed by a transform, tiled or shown once, smooth or pixelated (`bitmap_fill.rs`; `paint::set_fill`, the Fill panel's Picture, `flare fill bitmap`, `set_fill_bitmap`); pictures larger than 2048 by 2048 pixels are refused as fills. Not built: XFL import of bitmap fills (reported and left out: no real file here pins down the bitmap matrix's units), their export and SWF and HTML5 output (flat colour, reported), and the eyedropper taking a picture. |
| FLV/F4V/SWF detection | Done: `flare-flash` |
| `.sol` (shared object) container and AMF0 reading | Planned: belongs in `flare-flash`, with its own fixtures |
| Everything drawn on a layer stays on that layer (many elements in a keyframe) | Done: new shapes join the active layer's keyframe at the playhead, selection and every edit name one element, the exporters and `flare draw-rect` / `draw_rect` follow (docs/decisions/ELEMENTS.md) |
| Merge-drawing model (Flash planar-map shapes: edge bending, boolean cuts) | Partly: with Object Drawing (J) off, a shape's fill cuts the merged drawing under it and joins a fill of its colour, and its fill and line are separate elements, on every surface; edges are not shared, so bending one edge, a line splitting a fill and marquee selection of part of a shape are not built, and Object Drawing starts on |
| Pencil modes (Straighten, Smooth, Ink), the stroke-style badge and Insert > Stick Figure | Done: `flare_tools::stroke_mode` and `flare_tools::stick_figure`; the Line tool and Pencil are on the command line (`flare stroke line`) and the MCP server (`draw_line`) with a mode, where Animate has the Pencil mode in the options only; the figure is six layers, or with `--rig` / `rig: true` / Insert > Stick Figure with Rig a symbol of limbs with a ready rig, and Animate has no such command |
| AS3 decompile / ActionScript editing | A movie's AS3 is read as data (`flare-as3`: classes, declarations, method bodies as instructions, strings) and its strings patched in place, on the command line and the MCP server; decompiling bodies into statements, and editing or compiling ActionScript, are not planned for 0.1. Nothing is run |
| Moho projects, rig rendering | Not planned; import is a later milestone after the Animate workflow |
| FlipaClip layout profile, custom room layouts | Flare has dockable panels, Animate's icon strip, and named workspaces with Animate's switcher (five built in, the person's own saved under a name, each reset to how it was built in or saved); room layouts from OpenToonz profiles are not read by the interface |
| Auto-update with SHA-256 verification | Planned after the first release exists to update from |
| Windows installer (NSIS), Chocolatey | Planned; see [RELEASE.md](RELEASE.md) |
| Android build | Planned (the app exists; the store package is still to come) |
| P2P remote control | Not planned |
| Game ECS and game creation | Reversed: planned and in progress as `flare-game`; see [GAME.md](GAME.md). The C++ scaffold's systems were mostly empty, so the port defines their small behaviour and lists what is still open. Scripts stay unrun |
| Adobe/Harman AIR and Flex SDK targets (a Flash-era app toolchain) | Not planned: Flare publishes SWF and HTML5, and ActionScript is not run |
| OpenToonz's raster painting and xsheet | Not planned: they belong to a different kind of tool than Animate (Flare's own Raster Brush paints the document's bitmaps; OpenToonz's raster levels and their tools are what is not planned) |
| OpenToonz's FX schematic | Reversed: built as a scene layer's effect graph, the Effects panel (`flare-fx`, ARCHITECTURE.md), with Drop Shadow, Glow, Blur, Adjust Color, Tint, Opacity, Snow and Over written fresh, not ported from `stdfx` |
| Trace Bitmap (threshold, minimum area, curve fit, corners; a centerline mode) | Planned, high priority (drawing quality) |
| Motion Editor: per-property graphs, key drag and retime, per-property eases | Planned, high priority |
| Import SVG and Photoshop (a bitmap per layer, visibility, opacity); Illustrator later | SVG import and PSD import are in (SURFACES.md); Illustrator (`.ai`) is not started |
| Find and Replace, shared libraries and the Assets panel, History replay and Save as Command | Planned, lower priority |
| Layer depth (2.5D with the camera), and layers attached to the camera | Built: Window > Layer Depth, with its keys and the `.anicraft` import; see [decisions/LAYER-DEPTH.md](decisions/LAYER-DEPTH.md). XFL is not written (no public format description) |
| Legacy binary `.fla` (CS4 and before) | Partly built: the stage, frame rate, background and library names and types are read into a skeleton project with a warning; drawings, timelines, text and media are not (checked only on Ruffle's small MX 2004/8-era test files) |
| Contrast check for themes (`scripts/dev/contrast_check.py`) | Planned with custom themes |
| Pre-commit hook that kept the atlas of the code honest | Planned as a smaller hook: format check only |
| `cairn` (a log of sessions and lessons) | Not needed: `.codesight/` maps the code ([ENGINEERING.md](ENGINEERING.md)) and the git log is the history |
| Fixture generators and sample `.psd`, `.ai`, `.air` files | Ideas only; Flare writes its own fixtures when a feature needs them |
| Issue-to-fix map and regression script | Replaced by tests that name the behaviour they protect |

## Questions people ask

- **`.fla` files:** modern ones (CS5 and later, which are zipped XFL) and XFL folders import and
  export. Older binary `.fla` files (CS4 and before) are recognised and refused with a reason; open
  them in Animate and save as a modern `.fla` or XFL. Reading the old binary format is not planned for 0.1.
- **Saving in Animate's formats:** Save As offers `.fla` (the default), `.xfl` and `.flare`, and Save writes a document
  back to the `.fla` or `.xfl` it was opened from, as Animate does, with no `.flare` made. Not Animate's: no "Save as Copy", no
  compatibility choice of older Animate versions, and a pre-CS5 `.fla` cannot be written.
- **Opening and saving a file without changing it:** an imported `.fla`, XFL folder or `.swf` is kept whole with the
  project, so saving or exporting it while unchanged writes the original back byte for byte, and an edited export keeps every
  file the edit did not touch (bitmaps, sounds, settings). Opening never modifies the source. A legacy binary `.fla`
  is only a skeleton and keeps no source. See [decisions/LOSSLESS.md](decisions/LOSSLESS.md).
- **Pen pressure:** the Brush's width follows pressure (the Pencil's does not), for tablets that report force through the
  window system (Windows does). On macOS winit drops a tablet's pressure, so `flare-tablet` reads it from AppKit: a local event monitor
  sees the program's pointer events before the window does, takes the pressure of those a tablet made (the tablet's own events, and mouse events with a tablet subtype; a mouse or a Force Touch trackpad is not a pen), and passes every event on unchanged. On Linux winit passes a pen on as a mouse, so `flare-tablet` reads the pen from the X server
  (XInput2 raw events on the root window, which still arrive while winit holds the pointer during a drag; the "Abs Pressure" axis) and the window opens through X11 (XWayland under Wayland) when such a pen is
  plugged in; `FLARE_TABLET=off` keeps the native window system, and on macOS leaves the pen a mouse. Not built: Wayland's own tablet protocol, tilt, and
  the eraser end of a pen. It is untested on real hardware.
- **Pen side button:** tablet drivers send a pen's side button as a right click. On the stage, a right click while a pen
  is the device in use puts the Eraser in hand, and the next gives back the tool held before (the Brush, after an Eraser
  picked from the toolbar); picking any tool by hand ends the flip. A mouse's right click still opens the stage's menu.
  Animate leaves the button to the tablet driver's own settings. On macOS `flare-tablet` reads the right button's events
  too, and a pen arriving near the tablet counts as the pen in use: a UGEE driver sends a leave and an arrival before
  each press of the button, and the click itself as a plain mouse event.
- **Brush outline size:** the smooth line is cut at least four pieces between two input samples, a point every
  quarter of a unit; the saved outline leaves out the points both its edges pass within 0.02 of a unit of (the sag a
  round end is allowed) and never more than a tenth of the width there, so a straight run keeps its ends and a curve
  about a quarter of its points. The live preview and textured brushes keep every point. Strokes laid before this
  keep theirs; there is no Optimize (Animate's Modify > Shape > Optimize) to thin them yet.
- **Brush nib:** the Brush paints with a Round or Square nib set in Properties to an angle (0 to 359 degrees) and a flatness (1 to 100 percent), as in Animate's Nib Options. Size, nib and angle are remembered between sessions. Custom brushes: **New** keeps the nib in hand under a name (up to 32), choosing one puts its nib in hand, changing the nib while one is chosen edits it, **Delete** removes it, and they are kept with the preferences. "Zoom size with stage" is always on: the brush is in stage units, so it scales with the zoom, and there is no switch to turn it off. Not built yet: renaming brushes and the Nib Options dialog. The Brush shows its nib as an outline at the pointer, in place of the system pointer (the Pencil likewise shows a circle as wide as its line). Sync settings with Eraser is not built: the Eraser has a size of its own and a round tip only. The live preview while dragging is the finished stroke's own outline, ends and nib shape included.
- **Eraser:** as Animate's Erase Normal, dragging rubs out the fills and lines it passes over while it moves, on every shown, unlocked layer at the current frame, as one undo step; a click rubs out a dot. Its size is set in Properties with a slider (1 to 400 px) and its round outline follows the pointer. **Pressure sets size** (off by default, as Animate's eraser has no pressure) makes a lighter pen touch rub a narrower band, down to a tenth of the size; a mouse always rubs at full size. **Faucet** turns a click into deleting what it touches: a click on a filled, outlined shape's line takes the line, a click inside takes the fill, and the other part stays, as in Animate; a shape with one part goes whole. The cut edge of a fill gets no outline, as in Animate. Object Drawing shapes are spared unless selected, as in Animate. Symbols, bitmaps and text are not erased (text is broken apart first in Animate too); curves are cut as fine straight pieces. The Mode list has Animate's five modes (Erase Normal, Fills, Lines, Selected Fills, Inside) and a Square tip; `flare erase` and the MCP `erase` take the same modes, tip and Faucet along stage points. Not built: the eraser end of a pen, and Faucet taking one segment of a line (it takes the whole line the click touches).
- **Vector erasers** (not in Animate; after OpenToonz's): picked from the Eraser's list in Properties, as brushes are from the Brush's. Segment takes from each line the tip touches the stretch out to where other lines cross it (or all of it when nothing does), on lines drawn with a stroke and fills no wider than a line; Whole Line takes every shape the tip touches; Rectangle and Freehand take the shapes wholly inside the box or loop dragged. Not built: OpenToonz's Polyline type, Lines and Areas modes, Selective, Invert and the frame range.
- **Symbols:** Graphic, Movie Clip and Button exist as types (see [ARCHITECTURE.md](ARCHITECTURE.md)).
  Only the type is carried; a movie clip's own clock and a button's states are not run yet.
- **ActionScript:** not in 0.1. It is kept as data in imported files, never run or edited.
- **HTML5:** File > Publish writes an HTML5 Canvas page (one self-contained `.html` file) as well as a SWF, chosen in File > Publish Settings, where Animate has them: Loop timeline, Center stage and Make responsive. The page is baked like the SWF (tweens and symbols flattened, scenes played one after another) and has masks, gradients and strokes, with sounds embedded and started at their cues (the page asks for a click first, because browsers keep a page silent until then), but no scripting or interactivity, and it is not a CreateJS document. WebGL is not planned for 0.1.

## Gaps against Animate that remain

The outline column's color picker (the chip cycles a palette for now), classic tweens as their own kind (a motion tween on an instance is the nearest), shape hints, text menu
commands, command scripting, keyboard shortcut editor, browser sound and pen input, autosave for
every tab. These appear as dimmed entries in the menus until built ([UI.md](UI.md)).

## Lessons from the old project's log

- Check `git status --ignored` before a push: an ignore pattern (`build*`) once hid build scripts
  that were needed, and CI failed with exit 127.
- A push cancels CI runs in progress, so commits are batched into one push per cycle.
- A change is read by someone other than its author before it is pushed.
