# Interface

The workspace follows the familiar animation-tool layout: a tool strip on the left, the stage in
the middle with a bar above it (scene, zoom, view toggles) and rulers along its edges, panels on
the right (Properties, Library and Layers; Color, Align, Transform and History), the timeline below, and a
status bar. Panels dock, tab, resize and can be rearranged; `View > Reset Workspace Layout`
restores the default.

## Look

`flare-ui/src/theme.rs` (shared widgets and the icon set are in `flare-ui`, the workspace in `flare-animate`) holds the spacing, rounding and type sizes, and `theme_palettes.rs` beside it the palettes; colours are
named there and used by name. The default dark palette is flat greys with no tint, as animation
tools use, so the colors on the stage are judged against nothing colored; the blue-tinted dark it
replaced is the Blue theme. Every palette has three tones of ground, so neighbouring areas never
merge into one: the gaps between panels and the pasteboard darkest (`#1d1d1d` in Dark), the bars a
step up (`theme::chrome()`, `#282828`: the menu bar, the dock's tab rows and unchosen tabs, the
document tabs, the panel rail and the status bar), and the panels themselves lightest (`#323232`,
which the chosen tab shares so it reads as part of its panel). A test keeps each step at least
1.08:1 in every palette. Fields are a shade darker than the panel, labels a quiet grey (`#9a9a9a`)
and values near white (`#e3e3e3`). Text is 13 px (11 px small, 14 px headings), and a stack's tabs are 12 px in a
22 px row, so a panel's own content reads before its name. `chrome.rs` holds the shared widgets (icon buttons, section headers,
label/control rows) so every panel looks alike.

## Brand

The app icon is the flame on a rounded warm tile (`assets/flare-icon*.png`, `.icns`, `.ico`). The
interface shows it where it names the program: beside the name and version at the top of the Home
sidebar and in Help > About (`flare_ui::icons::app_icon`). The splash and its campfire use the
flame cut out of it (`icons::flame`). The desktop window carries it for the task bar and window
switcher on Linux and Windows (`flare-shell`'s `window_icon.rs`). A packaged macOS app takes its
name and icon from its bundle; a program run as built (`cargo run`) has neither, so it gives the
Dock the icon at start when it is not inside a bundle (`flare_platform::app_icon`), and the
desktop binary carries a small Info.plist of its own (`apps/flare-desktop/build.rs`, a
`__TEXT,__info_plist` section with `CFBundleName` Flare and no bundle identifier) so the menu bar
says Flare rather than the file's name.

## Icons

Icons are SVGs in [`assets/ui/icons`](../assets/ui/icons), drawn on a 24 x 24 grid with a 1.6 px
round stroke and a translucent fill for the body of a glyph. They are white on purpose: the app
tints them (dim, normal, hover, active, disabled), so one file serves every state and theme.
They are original drawings in a consistent duotone style, not copies of any other product's icons.

To add an icon, put an SVG in that folder. `build.rs` embeds every file, named after the file, and
the tests check that each one parses, draws something, is 24 x 24 and uses only white. A name used
in the code that has no file panics in debug builds and fails the tests.

## Magic Wand

The Magic Wand works on bitmaps. A click on one picks the pixels whose color is within the
Threshold (0 to 200, 20 to start, as in Animate) of the one clicked: each of red, green, blue and
alpha may differ by that much, compared premultiplied, so every clear pixel counts as the same
color. With Contiguous on (the default, as Animate's wand) only pixels joined to the clicked one
are picked; off, every like pixel in the picture. Shift-click adds to what is picked and Alt-click
takes away; a plain click on another bitmap starts again there. The picked pixels are striped in
the accent color over the bitmap, and the tool's options say how many there are. Delete (the key, Edit >
Delete, or Clear pixels in the options) makes them transparent as one undo step, which is how a
background is taken off a picture; Invert picks the others instead, to keep only what was
picked. Smoothing sets how soft the edge left behind is: Pixels keeps it exact, and Rough, Normal
and Smooth fade the kept pixels next to it over one, two and three pixels. Escape, Deselect All,
another tool, or an edit that takes the bitmap off the stage lets go of what is picked. A bitmap
in a group or a symbol is reached by editing it in place. Animate's wand works on a bitmap broken
apart into a fill; Flare's works on the bitmap itself, and a clear gives that one element a new
bitmap (the old one stays in the library while anything else shows it), so other frames showing
the same picture keep it whole. Picking and clearing run on the pixels worker
([PERFORMANCE.md](PERFORMANCE.md)); while one is out, further clicks wait for it.

## Blur and Smudge

Blur and Smudge work on bitmaps the way Clip Studio Paint's Blur and Finger tip do. Drag over a
bitmap: Blur softens what the stroke passes over, and Smudge picks up the colors under it and
pushes them along, as a finger through wet paint. Both work on the topmost bitmap under the start
of the drag (on a layer that is shown and unlocked, as the Magic Wand finds it), and the stage
shows the stroke as it is drawn. The whole drag is one undo step, Escape takes it back, and a click
blurs one spot (a Smudge click has picked up nothing to lay down). A stroke is a row of round dabs
whose width follows the pen's pressure. Its strength is a ceiling: going over the same place again
in one stroke does not blur or smear it further, so lift the pen and go again for more.

The options are Size (stage units, 1 to 1000; Blur starts at 80 and Smudge at 30, Clip Studio's
values), Strength, Hardness (how sharp the edge of a dab is; Blur starts soft, Smudge half way),
Pressure sets size, and for Smudge, Color stretch (0 to 100, 70 to start): how far a picked-up
color is carried along the stroke; at 0 it mixes in place. Each tool keeps its own settings.
Clear pixels blur and smudge too, so a picture's edge can be softened into the background. As
with a wand clear, a stroke gives that one element a new bitmap, so other frames showing the same
picture keep it as it was. Strokes are not mirrored by Symmetry or straightened by Shift. The
dabs and the new bitmap are made on the pixels worker; a large bitmap shows the stroke a few
times a second instead of every frame ([PERFORMANCE.md](PERFORMANCE.md)).

## Raster and vector layers

A layer is a vector layer, which takes shapes, or a raster layer, painted in pixels. New layers
are vector layers; **Insert > Timeline > Raster Layer**, the timeline's New raster layer button (a
layer with pixel squares, beside New layer) and New raster layer in a layer's right-click menu make
a raster layer. A raster layer is marked by the same squares before its name in the timeline. A
folder, mask, guide or camera layer cannot be a raster layer. There is no separate Raster Brush
tool: the tools follow the layer.

The Properties panel's **Layer** page (Layer Properties… in a layer's right-click menu in the timeline; it has no tab of its own) shows the active layer: its **Kind**,
its **Blend** mode, and Transparent with its Opacity slider (see the timeline above; exports always
draw the layer whole). Choosing the other Kind converts the layer so it looks the same: to Raster,
each keyframe's shapes, instances and pictures are drawn into one painting at two pixels to a stage
unit (one where that would be too large), and a keyframe of pictures alone is kept as it is; to
Vector, each painting is traced into filled shapes. The tracer gathers a picture's pixels into at
most 48 colors (gathering more coarsely when there are more), outlines each, and stacks them from
the color covering most pixels up, each shape covering its own pixels and those of the colors drawn
over it, so no seam opens between two colors; pixels less than half opaque are left out, so an
outline runs through the middle of an anti-aliased edge, and a translucent color shows the ones
under it through it (`flare_tools::trace`). The conversion runs on the pixels worker with a spinner
in the tab, is one undo step, and is refused with the reason for a locked layer or a tweened
keyframe; a document changed while it ran is left as it is and says so
(`flare_runtime::convert_layer`). The layer's right-click menu has no kind, blend or transparency
controls; those are in the tab.

On a raster layer the **Brush** paints pixels. Drag on the stage: the fill color is painted into
the topmost picture of the layer's keyframe under the start of the drag, or, with none there, into
a new clear picture the size of the stage at two pixels to a stage unit (one, for a stage too large
for that), so a stroke stays sharp on a high-density screen and when zoomed in to 200%; the stroke
places it on the layer (a keyframe is made as drawing a shape would make one; the picture is named
Painting in the library). A second stroke over the first paints into the same picture, so the two
can blend. A locked or hidden layer is refused with the same message drawing a shape there gives.
The whole drag is one undo step, Escape takes it back, and a click paints a dot.

The Brush's options there start with **Preset**: Round (hard and opaque, its width following the
pen: where it starts), Soft Round, Pencil, Ink, Marker, Airbrush, Wet Paint and Blender. Each is
shown in the list by the mark it paints, an S-shaped pen stroke that swells and eases off, laid by
the stroke engine itself in white along the vector Brush gallery's sample stroke and tinted with
the text color as that gallery's swatches are, so the two lists look alike and the chosen entry
takes the highlight (a brush that mixes is drawn across a grey band, which it smears, so the
mixing shows), and the brush in hand is drawn the same way
under the list, redrawn as its options change (`flare_tools::blend::raster_swatch`). A preset sets
every option below it, and once one is changed the list says Custom
(`flare_tools::blend::RasterPreset`). Color mix (0 to 100%, 0 to start) is how much of the color
under the brush mixes into the paint, as wet paint does: at 0 the paint lays as it is, at 100 the
brush only smears what is there. The brush carries what it picks up, a running mix of the colors it
has passed over, and Color stretch (0 to 100, 30 to start) is how far it carries them, as with
Smudge. Clear pixels have no color to give, so on a clear picture the paint lays as it is whatever
the mix. Only the picture being painted mixes in: paint over a picture on another layer, or over
vector shapes, does not take their color. The other options are Size (1 to 1000 stage units, 20 to
start), Opacity (the most a stroke covers: going over a place again in one stroke does not build it
up further), Hardness (100% to start: the edge is one pixel of anti-aliasing; lower it for a soft
edge) and Pressure sets size.

On a raster layer the rubbing **Eraser** rubs pixels out of the painting under the start of the
drag, leaving them clear, with its own Size, Strength, Hardness and Pressure sets size; like the
Brush there, going over a place again in one stroke takes no more, and the drag is one undo step.
Where there is no painting under the start it says so. Its faucet mode, and every other tool, work
on a raster layer as on any layer. On a vector layer the Eraser has a Size slider and Pressure sets
size too (off to start), so a lighter pen touch rubs a narrower band.

Like Blur and Smudge, a stroke is a row of round dabs, worked on the pixels worker, and is not
mirrored by Symmetry or straightened by Shift. Each stroke keeps the picture it replaced as its
undo step, so the undo history holds at most 2 GiB of such pictures and forgets its oldest steps
past that (`flare_history::MAX_UNDO_PIXEL_BYTES`); the newest step is always kept.

## Layer Depth

Window > Layer Depth (in the icon strip by default, and in the Small Screen workspace) is Animate's Layer
Depth panel: each layer of the scene, nearest first, with a row for its name and Attach box, then its
depth behind the stage as a number of pixels, a key diamond and a track. The track runs from the nearest
depth on the left to the farthest on the right, laid out by how far a layer moves when the camera pans, so
the room near the stage is not taken up by far depths. The stage plane is marked on it.

The diamond keys the layer's depth on the frame shown (it is filled while a key is there, and clicking it
removes the key); between keys the depth tweens linearly. Typing or dragging a depth on a keyed layer keys it
on the frame shown. Attach keeps a layer where it is on screen while the camera moves, which suits titles and
HUDs; a layer drawn in the camera's preview moves with the camera otherwise. Deeper layers move less when the
camera pans or zooms, and the camera's picture, every export and the SWF and HTML5 pages show it. A value
dragged is applied when it is let go, as one undo step. The rules are in [decisions/LAYER-DEPTH.md](decisions/LAYER-DEPTH.md).

## Layer parenting

The Layer page's **Parent layer** menu (also **Parent Layer** in a layer's right-click menu in the
timeline) makes the active layer follow another layer, as Animate's layer parenting does: the
child moves, turns, scales, slants and mirrors with the symbol instance on its parent layer, at
every frame, classic tween and motion guide included, and its own keyframes still move it on top.
A child of a child follows both. The link is made at the current frame and nothing moves there:
the parent's pose at that frame is the pose the child was drawn against, and only later changes
are passed on. The parent layer needs a symbol instance at that frame (a drawing is converted
with F8 first); a layer cannot follow itself or a layer that follows it, and folders, masks,
guides and cameras neither follow nor are followed. A child layer shows a link before its name in
the timeline. Selection boxes on a child sit where it is drawn, and dragging or transforming its
instances follows the pointer. Each change is one undo step (`flare_tools::layer_link`).

The **map of layer parents** (`workspace/parent_map.rs`), opened by the link button in the
timeline's bar or the layer menu, shows the whole tree: each layer that follows nothing, and under
it, set in, the layers that follow it, with an arrow from each up to the layer it follows and
"follows ..." beside it (`flare_tools::layer_link::hierarchy`). Dragging a name onto another
makes that layer follow it, a drop on **No parent** frees it, and a right click offers the Parent
Layer list. A click on a name makes that layer the active one and selects what it shows on the
stage at the playhead, so each name can be matched with its drawing.

## Blend modes

The Layer page's **Blend** menu sets how the active layer's picture is mixed with the layers under
it, with the names painting programs give them: Normal, Darken, Multiply, Color Burn,
Lighten, Screen, Color Dodge, Add (Linear Dodge), Overlay, Soft Light, Hard Light, Difference,
Exclusion, Hue, Saturation, Color and Luminosity. Each change is one undo step. The layer is drawn
on its own and mixed with what is under it, on the stage and in every picture and movie exported
(`flare_document::LayerBlend`, drawn by vello's blend layers in `flare-render`); two blended layers
are each mixed in turn. A folder, mask, guide or camera layer draws nothing to blend, so the menu
is dimmed there (the tab says why), and a layer inside a symbol is drawn as Normal. A Flash movie, an HTML5 page and
an Animate file have no blend mode on a layer: they draw it as Normal and their notes say which
layers.

**Modify > Convert to Bitmap** (also on the stage's right-click menu) turns what is selected into
pixels, so the Brush on a raster layer, Blur and Smudge can work on strokes drawn with the Brush, Pencil or
any other tool. The selected shapes, symbol instances and bitmaps of one keyframe become one bitmap
of how they look at the playhead, one pixel to a stage unit, trimmed to what is not clear, in the
same place on the same layer; it takes the place of the topmost of them, and is selected. It is one
undo step, and goes one way: the pixels keep no outlines to reshape. The layer's mask, effects and
transparency and the camera are not drawn into it, since they belong to the layer and still apply to
the bitmap. A selection over two keyframes or layers, a tweened keyframe and a locked layer are
refused with the reason. The drawing runs on the pixels worker. The command line and the MCP server
can also draw it at 2 to 4 pixels to a unit (`flare convert-to-bitmap --scale`, `scale`); the
menu has no setting for it yet.

## Splash

On a plain launch (desktop with no file named, and the browser build) a splash shows for 2.5 seconds or until a click or key. It is laid out as Animate's: a card with rounded corners and a soft shadow in the middle of the window (which a plain sheet hides meanwhile), light on the left with the mark (the flame on a dark tile), the name beside it, the version, the tagline and a line on who makes Flare, and "Loading…" at the bottom; on the right, set in with a white margin and its own rounded corners, Flare's own picture: a campfire at night under a moon and stars, between pines, with embers rising (`assets/ui/splash.svg`, no text in it); the fire on its logs is the app's mark, painted there by `flare-ui`'s `splash::paint`. The words are set by `workspace/splash.rs`, so they are translated like the rest. In a small window the card scales down to fit. Neither Animate's nor the old program's artwork is used.

## Planned features are visible

Controls for features that do not exist yet are drawn at full fidelity but dimmed, and say so on
hover ("Not available yet"). They are built with the `mock_*` helpers in `chrome.rs`, and menu
commands that are planned are `MenuEntry::Mock` entries in `MENU_LAYOUT`. Finding them is a search
for `mock_` and `Mock(`; building one replaces it with the real control.

Still planned (everything else in the menus and panels is built):

- Library: folders.
- Edit, Modify, Text, Commands and Help entries still listed dimmed in the menus (Window and the Help windows are real now: panels come to the front, About and a read-only shortcut list).
- Debug > Movie Scripts... reads a movie's classes and strings. Showing instructions also shows recovered statements for supported methods; replacing strings is still only in the command line and the MCP server.

## Top bar

The window has no system title bar, so the document's name is not written twice: the top bar takes its place. It is Animate's own bar: the home mark, the in-window menus where there is no native menu bar (File, Edit, View, Insert, Modify, Text, Commands, Control, Debug, Window and Help; Debug is dimmed, as Flare has no scripts to debug), and at the right Play, Publish and the workspace switcher, then the window buttons. The document's name is on its tab, undo and redo are in the Edit menu and on their keys, and Preferences are in the Edit menu. Empty space in the bar moves the window and a double click zooms it; the workspace asks and the desktop app does it (`WindowRequest`), so the UI crate stays free of window code.

The corner is laid out first, from the bar's right end, with its last button centred over the rail's icons below it, and the menus get what is left; a window too narrow for every menu keeps the last ones in a "»" menu after the others rather than letting them run under the corner (`workspace/top_bar.rs`).

On macOS the bar is 28 px high with room at the left for the window's own buttons. On Linux and Windows the window opens without the system's frame and the same bar carries its own minimize, maximize or restore, and close buttons at the right (close asks about unsaved work like Quit does); the window is resized from its edges and corners by the system's own resize (`drag_resize_window`), and `FLARE_SYSTEM_TITLEBAR=1` brings back the system's title bar for a window manager that does not get on with this. Not done: Windows 11's Snap Layouts flyout over the maximize button, which needs a hit-test hook that Flare's no-`unsafe` rule keeps out for now, and the shadow and rounded corners a compositor gives a framed window. This has been built and its logic tested on macOS only; it has not been run on Linux or Windows.

### Folding menus, panels and sections

Where Flare draws the menus, click the chevron beside Home to put all the menus under **»**.
Click the chevron again to spread them across the bar. The native macOS menu stays in place.

The **Hide panels** button beside the playback and publishing controls gives the stage the space
used by the tool strip, docked panels, timeline and icon strip. Click **Show panels** in the same
spot to return to the previous layout. Choosing a panel from Window also brings the dock back.
Hiding the panels closes any open flyout and leaves the saved workspace unchanged.

For room without losing the whole dock, a stack of panels can be minimized or expanded from the
buttons at the right of its tabs. **Minimize** (or a double click on any of its tabs) folds a stack
in a column, such as the timeline, down to its row of tabs, and a stack beside the stage, such as
Properties, to a column of its panels' icons as narrow as the icon strip; the stage or the panels
beside it take the room. A click on one of its tabs or icons, or the same button, opens it again
as big as it was, with that panel in front. A stack cannot be minimized when nothing beside it
would stay open to take the room (the button is dimmed). **Expand** makes one stack fill the
dock, hiding the tool strip, the stage and the other panels until **Put the panels back**.
Choosing a panel from the Window menu opens it when it is minimized or out of sight. Folds last
for the session: nothing saved changes, and a change of workspace or Reset Layout forgets them
(`flare_dock::Folds`).

In Properties, Align, Transform, Info, Effects, Preferences and Publish, click anywhere on a
heading with a chevron to fold or reopen that section. Sections start open, apart from Publish Settings, and one with the same title is folded wherever it
is shown.
A screen reader gets the heading and its expanded state. These switches last for the session.

### Small windows

The desktop window is never smaller than 960 by 600 points (`MIN_WINDOW_SIZE`), the least the workspace is laid out for. When the window changes size the panels keep their width and the stage gives way, as in Animate: a split whose size changed keeps each side that does not hold the stage at its size in points, and the stage's side takes the rest, down to 240 points before the panels give way too (`flare_dock::keep_panel_sizes`, run before the dock is drawn). The tool strip is never narrower than one tool. The timeline starts at about a quarter of the height under the top bar, as Animate's does (`flare_dock::TIMELINE_SHARE`, 0.26), and can be dragged down to 110 points but no shorter (`MIN_TIMELINE`): its tabs, its toolbar, the ruler and one layer, so a scene of one or two layers keeps no empty band under them; more layers scroll. The timeline's toolbar takes a second row when the timeline is too narrow for it, rather than losing its last buttons; its dividers are one row tall and its controls are not grouped, so a wrapped row cannot push the ruler and layers out of sight, and the status bar's message is cut short rather than run under the document's facts. `workspace/tests/narrow_window.rs` draws the workspace at the smallest size and at usual ones and checks that nothing is cut off at the window's edge or past the end of a bar.

## Screen readers

On macOS, Windows and Linux the desktop app gives screen readers (VoiceOver, Narrator, Orca) the
interface through AccessKit, which egui builds into its widgets; Animate's interface gives them
nothing. The tree is made only while a reader asks for it (`flare-shell` turns it on when the
reader's first request arrives and off when it lets go), so nobody else pays for it. The window
opens hidden for the moment it takes to attach AccessKit, which must exist before the window is
shown. Flare's own drawn widgets say what they are: an icon button (`chrome::icon_button`, which
the tool strip, the top bar and the panel toolbars use) is a button named by its hint, read as
pressed when it is on and unavailable when it is dimmed; the strip's icons are buttons named for
their panels; a swatch is a button named by its hex value. Not yet named: the stage and the
timeline's frame grid, which are drawn as one surface each. The tree is tested; it has not been
tried with a real screen reader yet.

## Type

Interface text is Source Sans 3 Regular (`assets/ui/fonts`, SIL Open Font License, licence text beside it), embedded in the program and placed ahead of egui's built-in fonts, which still cover the glyphs it lacks. On macOS the top bar is 28 px tall, the height of the title bar it replaces, so the window buttons the system draws sit centred in it.

## Number fields

Every number field (Properties, the Align panel, the dialogs, the timeline's frame rate) can be
dragged, or clicked and typed into, and what is typed may be a sum, as in Inkscape: `1280/2` sets
640, `(1920 - 100) / 2` sets 910. `+ - * /`, `^` for a power, brackets and signs work with the usual
precedence, and `×`, `÷` and `−` are read as the operators they look like; a unit the field shows
(`°`, `%`, `px`) may be typed after the sum. Text that is no number or sum, or comes to no finite
number (`1/0`), leaves the value as it was. At most 256 characters and 32 levels of brackets
(`flare_core::arithmetic`, `flare_ui::number_field`).

## Default layout

Every side panel (Color, Align, Transform, Info, Swatches and the rest) can be shown or hidden and floated: the buttons at the right of a stack's tabs, and its tab's right-click menu, float the panel in a window of its own over the stage, collapse it to the icon strip or close it; a floating window's own buttons dock it again or collapse it, and its close box closes it. A closed panel comes back from the Window menu, docked; one dragged out of its stack to another stays there. Every such panel always has a tab to drag it by, even alone: one dropped beside another panel, or saved that way by an older version, gets a stack of its own (`flare_dock::stack_lone_panels`; the stage and the tools have no tab). Where each is, floating, closed or docked, is kept with the layout (`Layout::floating`, `Layout::closed`).

Left to right: the tool strip, the stage with the Timeline and Output tabs under it, one stack of tabs (Properties, Library and Assets, as Animate's Essentials has them), and the icon strip at the right edge. As in Animate, the stack runs the window's whole height and the timeline sits under the stage alone, so a long Properties panel is not cut short. Output keeps every message the status bar showed, so a refusal that scrolled past can be read again. The Window menu brings any panel to the front, or opens it beside the strip when it is kept there; a panel that was closed is docked again beside the side panels, in any workspace. Any docked panel can be dragged to another stack or out on its own, and View > Reset Layout restores this arrangement. A layout saved with the timeline running under the stack opens as this default; one saved before the strip existed opens with every panel docked where it was.

## Workspaces

Drawing puts Properties and Layers above Color and Swatches. Rigging puts Rigs and Library above
Transform, Properties and Layers. Compositing gives Effects and Shaders a wider stack with Layers,
Properties and Library below it. Animator remains the animation layout.

The workspace switcher sits at the top right, left of the gear, where Animate has its own, and Window > Workspaces lists the built-in ones. They are modelled on Animate's: **Essentials** (the default above), **Animator** (the timeline above the stage, Properties, Library and Assets in one stack on the right and Color, Swatches, Align, Transform and Info in a second under it), **Designer** (the timeline on top, Properties left of the stage, and Library and Assets, Align, Info and Transform, and Color and Swatches in three stacks on the right), **Classic** (the timeline on top, Properties and Assets on the right, everything else in the strip), **Game** (the timeline below the stage, Hierarchy and Game Assets in a column on the left, the Game scene view over a stack of Inspector, Events, Properties and Transform on the right) and **Small Screen** (every panel in one stack on the right and nothing in the strip). Panels a workspace does not dock are in its icon strip.

Each workspace keeps the changes made to it while it was in use, as Animate's do: switching away and back finds it as it was left. View > Reset Layout, or the arrow beside the one in use in the switcher, takes it back to how it was built in or saved. The switcher's New workspace field saves the arrangement on screen under a name (up to 40 characters, at most 20 of them; the same name in any case replaces the one saved) and makes it the one in use; the cross beside one of the person's own forgets it, and Essentials comes back when it was in use. A refusal says why in the status line. The workspaces are kept between sessions in the layout file with the arrangement on screen (`flare_dock::Workspaces`, at most 1 MiB); a file from before workspaces opens as Essentials arranged as it says, and a damaged one is refused and changes nothing. The panels and their arrangement belong to the window: the document is never touched.

Publish (the button beside Play, and File > Publish) opens a popup in the middle of the window, like Preferences. It lists the formats (Flash .swf, HTML5 Canvas .html, animated GIF .gif, MP4 .mp4, the picture as H.264 and the cued sounds as AAC, and QuickTime .mov, the same picture and sound branded for QuickTime, both written by Flare itself with nothing to install; the browser build does not make either yet) and the Publish button, which then asks where to save, starting from the document's own folder and name (`scene.fla` publishes `scene.swf`, `scene.mp4` and the rest beside it; a new document is `Untitled`), and writes each format ticked side by side under the name chosen. A new install has MP4 alone
ticked (the browser build, which cannot write a video yet, has the animated GIF, and dims MP4 and
QuickTime with the reason); the Flash movie and the HTML5 page are a tick away. Preferences saved
before MP4 was the default with the formats as they came (Flash and HTML5, nothing else) are
read as never chosen and get the new default; any other choice is kept
(`PublishSettings::update_old_defaults`). There is no Share section: buttons that only opened YouTube or Twitter, with the file still to add by hand, were taken out until sharing can upload (see the roadmap). File > Publish Settings shows the same format choices on their own. File > Export has Image, Movie, Flash Document (a `.fla`, which Animate opens) and SVG (the frame on show, as a picture; animated SVG is not built). Image writes the frame on show in the format its name's ending gives (`png`, `jpg`, `bmp`, `tga`, `tif`, `webp`, `qoi`, `pnm` or `pam`, `ico`, `exr`, `hdr`, or `psd`, one flattened picture; a name with none is a PNG), over the stage colour or see-through when the background is transparent (File > Export > Export with a Transparent Background switches it, the same setting as Publish Settings' box, and then reads Keep the Stage Color in Exports), and a format with no alpha channel refuses that by name. Movie writes the whole animation by its ending: an animated GIF (the default), an APNG, an MP4, a QuickTime movie, or a WebM, Matroska, AVI, MPEG or Flash video, which need ffmpeg on the computer and say so when it is missing. The browser build writes Image and Movie as downloads named by a prompt, with the same endings: a still format, a GIF or an APNG; an MP4, QuickTime or ffmpeg movie is refused there with the reason.

The command palette opens from the search button at the top right, or Ctrl+K (also with a native menu bar): a search box over every command and tool, matched by the letters of the query appearing in the name, run with a click or Enter, stepped through with the arrow keys, closed with Escape. It is AniCraft's (storytold/anicraft), re-implemented for Flare's command registry. A phone or tablet gets the touch form of the workspace: the panel rail, the dock's tab bar and every widget grow to finger sizes (`Workspace::set_touch`); the web build detects one and the Android build always uses it. A touch window narrower than 600 points is a phone, and then every side panel is put into the icon strip, so the stage keeps the width and each panel opens as a sheet over it (`workspace/phone.rs`). The icon strip and, on a touch screen, every menu scroll when they are taller than the window, so the Window menu's last entries (Workspaces) are reached by a finger. Widening the window gives back the arrangement that was there, and the layout saved between sessions is never the phone's. Pinching the stage zooms about the fingers, as the trackpad's pinch does. Not done: a compact top bar and a bottom toolbar.

Theme: the General category also has Theme, a list of sixteen with Dark the default (`flare_ui::theme::Mode::ALL`, in the order the list shows them). First come the greys from darkest to lightest, the steps Animate's interface brightness takes: Darkest, Dark, Medium grey, Light and Lightest. Then High contrast (white on black, hard edges, a yellow accent), then the tinted ones: Neutral, Blue, Teal, Green, Clay, Rose, Synthwave, Liquid Glass, and the light Sepia and Mint. Each palette is a set of colors in `flare-ui`'s `theme_palettes.rs`, read by name through functions (`theme::text()`, `theme::panel()`), and says whether it is light, which puts egui's light widgets under it. The choice is kept with the preferences by its code (`dark`, `contrast`, `sepia`); a code Flare does not know is Dark, and a profile may name any of them (`flare_profile::THEMES`, which a test keeps the same as the list). Colors drawn on the document itself (the stage, guides, selection handles, the timeline's span colors) are the same in every theme. Tests hold every palette to the same rules: text at least 7:1 against every surface, labels 3.5:1, three tones of ground at least 1.08:1 apart, and the accent at least 3:1 on a panel. A label on an accent fill is white or black, whichever reads better (`theme::ink_on`), as High contrast's yellow needs black. Nobody has looked at the new palettes on a screen yet, so expect rough edges in places that draw their own colors.

Language: the General category of Preferences has a Language list, "System locale (English)" first and selected by default (the name in brackets is the language the system's locale maps to, English when Flare has none), then English, then the languages written in Latin letters alphabetically by their own names (Deutsch, Español, Français, Português (Brasil)), then the others by language tag (日本語, 한국어, 简体中文); each is written in itself. The code keeps the same order (`Language::ALL`, and a test checks it). The words are Fluent files, one per language and section, in `localizations/<language>/<section>.ftl` (`en`, `de`, `es`, `fr`, `pt-BR`, `ja`, `ko`, `zh-CN`), compiled in; a message a language lacks is shown in English. Everything the interface says is a message (menus, panels, tools and their hints, dialogs, status text, the names a new document gives its scene and layer, how long ago a project was opened); only "Flare", units, product and format names and what the person typed stay as they are. A file added to `localizations/en/` is a section with no registration, and every other language must have the same file and keys (the build stops, and tests check the keys, the `{ $placeholders }`, that no key is in two files, and that a count takes its language's plural form). Code asks for a message with `tr!(workspace, "key")`, whose key is checked when the program is built; a test draws every tool, panel and window in a pseudo language that puts each message between ⟦ and ⟧ and fails on a word outside the marks, and another reads the source for plain English given to a widget. Not yet translated: the text of errors that come from the libraries (a file that cannot be read, a document the editor refuses), which is shown in English after a translated sentence, and the command line and MCP server, which speak English. The translations were written by the maintainers' tooling and want a native reader's review. Japanese, Korean and Chinese need fonts with their characters, so the interface carries Noto Sans CJK cut down to the national character set of each (about 3.5 MB together, `scripts/fonts/subset_cjk.py`) and a test checks every character in a translation is in its font; the language list draws each name in its own font, so it reads right whatever the interface speaks.
Discord: the General category of Preferences has a checkbox, "Show Flare in my Discord status", on by default (`discord_presence`). On the desktop it works when the build was made with a Discord application id (`FLARE_DISCORD_APP_ID`); where it cannot work the checkbox is dimmed, and says why on hover: in the browser, on a phone or tablet, or in a build without the id. What is sent is in [DISCORD.md](DISCORD.md).


A selected Graphic instance has a Looping section in Properties, as Animate's does: Options (Loop, Play Once, Single Frame, Loop Reverse or Play Once Reverse; the last two count down from the First frame, wrapping or holding the symbol's first frame) and the First frame it starts on, counted from 1. Each change is one undo step. The Frame Picker button beside First opens a window of small pictures of the frames inside the selected Graphic, its keyframes only or every frame (up to 300), at a size set by its slider (40 to 240 points), all drawn over the same area so they line up; a click on one makes it the First frame, one undo step (`workspace/graphic_frames.rs`). A Movie Clip, a Button, artwork or several selected things show no such section, because only a Graphic follows the setting (a Movie Clip loops from where its instance starts; a Button shows its Up state).

The Timeline's frames are small fixed cells (10 points at the normal zoom), not the panel's width shared among them: the scene's frames, and on to the end of the longest sound, are followed by a panel's width of empty cells past them or past what is in view, whichever is further, so the timeline has no end: scrolling right always finds more frames, one can be clicked however far along and F5 holds the layer out to it, so an animation can run an hour or longer. A sound longer than the scene can be scrolled to whole and its frames clicked. Only the cells in view are drawn, so a long scene draws as quickly as a short one (`timeline_view::shown_frames`). The timeline scrolls with the wheel and its scroll bars, never by dragging, so a drag in the frames only ever edits them. The layer names stay at the left while the frames scroll sideways, and the ruler stays at the top while the layers scroll down. The frame rate is set in Properties > Doc (a click on empty stage shows it): a number field from 0.01 to 240 frames a second (29.97 and 12.5 too), applied when let go or on Enter, as one undo step, and dimmed while a symbol is being edited, since the rate belongs to the whole document. The edge between the names and the frames drags sideways to make the names column wider or narrower (120 to 600 points, 230 to start), and the width is kept with the preferences. The timeline's toolbar starts with what is done to layers, over their names as in Animate: New Layer, New Folder, the Folder menu, Motion Guide, Mask and Delete (a new layer goes just under the active one, in its folder, so it is found where the eye already is rather than at the bottom of a long list; under a folder it follows what the folder holds, and under a mask or motion guide it follows the layer that one acts on, `flare_commands::layers::add_under`); the playback buttons, the frame number and the rest start over the frames, or just after the layer buttons when the column is narrower than they are. A sound's bar shows its waveform, enlarged to the sound's loudest moment (at most twenty times) so a quietly mixed track fills the bar as a loud one does, and moving the paused playhead is silent: there is no scrub. Pressing Play from inside a sound plays the rest of it, from where the playhead is, and the sounds cued inside the symbols on the stage play with the scene, through every symbol they are nested in (a graphic that loops starts them again each time round), unless their instance is kept silent: Properties > Object > Instance has a Sound row, "Play the sounds inside", one undo step and saved with the project (`flare_eval::sound_starts`, `Instance::silent`). With the playhead on a sound of the active layer, Properties > Frame has a Sound section, as Animate's Sound section and Edit Envelope do: the frame it starts on (moving it, as dragging its bar does), how much is cut from its beginning and how long of it is heard (or To the end), in seconds; each change is one undo step, the bar on the timeline is as long as the part heard and its waveform starts where the cut does, playback and exported movies play only that part, and the project keeps it (`SoundTrim`, `flare_editor::media::trim_cue`; published SWF and HTML5 files and a saved `.fla` still play the whole sound). A sound is put in a symbol by importing it while the symbol is edited, or by dragging it there from the Library; it joins the project's library when the symbol is left. Exported movies mix the same sounds. The zoom (Ctrl/Cmd and the wheel, the buttons, or the slider after them) widens or narrows them from a tenth of a point, so a scene of thousands of frames is seen whole, to 40 points, and Fit sets the zoom at which the scene fills the panel; zoomed far out only the numbered frames have ticks on the ruler. Onion skin is the first of the two onion buttons in the timeline's toolbar; the second shows the ghosts as outlines, the two fields beside them are how many frames before and after are shown (up to 12 each), and the arrow after them opens its settings: Frames before and Frames after as sliders, Outlines, Tinted, the colors of earlier and later frames, and Reset colors. The ghosts are of the active layer only (with the layers inside it, for a folder), so the frames around the drawing being worked on stand out; choosing another layer shows that layer's. Tinted, as Animate's onion skin is by default, draws earlier frames in blue and later ones in green (lines in the color, fills in a pale shade of it, so the drawing still reads); off, each ghost is a faded copy in its own colors. While onion skin is on, the ruler shows its range as a band from the earliest ghost to the latest with a handle at each end in that side's color, and dragging a handle sets that side's range without moving the playhead. The range, outlines, tint and colors are kept with the preferences; whether onion skin is on is not, so a session starts with it off. Onion skin is a view of the stage and is never exported. While Loop playback is on, a bar along the top of the ruler shows the loop range, as Animate's does: faint over the whole scene until one of its handles is dragged, then strong over the frames that play round and round, so one stretch of a long scene can be watched while it is worked on. A playhead before the range plays on into it, and one after it goes to its start. A double click on the bar loops the whole scene again. The range belongs to the open document's tab, is cut to the scene if the scene gets shorter, and is never saved (`flare_editor::loop_range`). Edit Multiple Frames (the button after the onion buttons, View > Edit Multiple Frames, Alt+Shift+E as in Animate 2024) shows every keyframe in a range at full strength in its own colors and lets them be edited together, so a whole animation can be moved, scaled or turned and stay the same from frame to frame. Its bracket runs along the bottom of the ruler, over the whole scene until an end is dragged; a double click on it takes in the whole scene again. While it is on, a click picks what is under the pointer on the playhead's frame and then in the other keyframes shown (nearest first), and Select All and the Lasso take from all of them, on shown, unlocked layers; Move, the arrow keys and Free Transform then change them all as one undo step. Onion skin rests meanwhile, its markers hidden. Selecting frames does the same without the switch: with more than one frame of a layer selected in the timeline (Shift-click), those frames are the ones edited, and only that layer's keyframes in them are drawn, picked and changed, so a run of drawings is moved, scaled or turned by selecting it, then clicking or Select All on the stage and dragging. A click on a single frame goes back to the playhead's frame alone. The Paint Bucket and Ink Bottle paint across them too: one click fills (or outlines) what is under it in every keyframe of the frames edited, or fills the area the lines close off there, each keyframe looked at on its own, as one undo step; a keyframe where the click lands on nothing to paint, or on a part left open, is passed over, and no keyframe is made. So a shirt is colored through a run of drawings by selecting the frames and clicking it once. The keyframes share the detail an area is looked for at, so a click over many of them, zoomed in, still answers at once. The switch, when on, wins: its bracket and every layer are what is edited. At most 120 keyframes are drawn at once (`flare_tools::multi_frame`). The Selection tool drags a selection box from empty stage: when it is let go, every element with its middle or a point of its outline inside is selected (Shift adds them to the selection), and on several frames edited together it takes from all of them as the Lasso does; a click on empty stage lets go of the selection. Ctrl/Cmd+A is Select All and Ctrl/Cmd+Shift+A Deselect All, as in Animate. The Selection and Free Transform tools pick a picture (a bitmap) anywhere in its rectangle when no shape is under the pointer, so it can be moved, scaled and turned; the tools that paint, erase or edit points keep to shapes.

Each layer has a Solo button (a ring with a dot) and a speaker before its eye and lock, as the layer menu's Solo and Mute do (`flare_commands::layers::{toggle_solo, toggle_muted}`, one undo step each, saved with the project). Over the layer names, in the ruler's row, the same five buttons act on every layer at once (`workspace/layer_header.rs`): the eye, lock, speaker and outline square turn their toggle off on every layer when all have it and on for all otherwise, and Solo takes solo off every layer when any is solo (else makes all solo); each is one undo step, the outlines none. The button is lit when every layer has its toggle (any, for Solo). While any layer is solo, the stage shows only solo layers (and what is inside a solo folder); exports, publishing and the camera's preview still draw every visible layer, as Solo is a way of looking. A muted layer plays none of its sounds, nor the sounds inside the symbols on it, in playback and exported movies; a muted folder mutes what it holds (`Timeline::is_muted`). A double click on a sound's bar opens its sound editor. Properties > Frame > Sound has a Duration field, 25% to 400% of how long the sound was recorded, and a 100% button: the sound plays longer or shorter at the same pitch (WSOLA, `flare_audio::Audio::stretched`, made on the sound worker; `Stretch`, `flare_editor::media::stretch_cue`), its bar grows or shrinks with it, and the sound editor's Hear plays it as recorded. Every section header in a panel folds what is under it when clicked (`flare_ui::chrome::section`, kept while the program runs); Publish settings in Properties > Doc starts folded (`folded_section`). Properties > Doc starts with the stage's size and frame rate in larger type, then the turned view's angle and Upright, always shown; its dial is three times the usual size (`flare_ui::fields::LARGE_DIAL`). Properties > Object shows the layer's Effects (with a key button beside each setting, keying it on the playhead's frame; between keys a setting goes in a straight line, `flare_fx::Key`). The dock is not laid out while the window is minimized or narrower than a stage or shorter than the timeline (`flare_dock::too_small_for_panels`), so panels keep their sizes when the window comes back.

A click on any cell, an empty one past the layer's end too, makes its layer the active one, puts
the playhead on it and shows it selected in Animate's blue (as are frames selected with Shift); the
frame number in the toolbar follows the playhead there rather than pulling it back into the scene. It
is the number alone, a size up from the rest of the bar, and counts from 1, as the ruler and the status bar do: the first frame is 1. The click also selects on the stage what that layer shows on the frame (nothing on a hidden or locked layer), and the Properties panel turns to Frame, where its tween is set. Dragging over the rows from a held frame or an empty cell selects frames across every layer the drag passes, the same frames on each (folders left out); Insert Frame and Insert Blank Keyframe then act on each of those layers at the playhead, and Insert Keyframe, Clear Keyframe and Remove Frames on every frame selected (Insert Keyframe makes each a keyframe of its own), as one undo step, leaving a layer where it cannot be done as it is. A keyframe's first frame, or a clip anywhere, drags that keyframe instead. The timeline's toolbar has the frame commands used most, after the frame number: Insert Keyframe (F6), Insert Blank Keyframe (F7), Insert Frame (F5) and Remove Frames (Shift+F5). They are the commands of the Insert menu and of the frames' own menu, act on the active layer at the playhead (Insert Frame at an empty cell past a layer's end holds its last keyframe out to it; on a layer with no frames yet, such as a sound's, it makes blank frames up to the playhead, as Animate does), say their name and keys when pointed at. A lock keeps the stage from changing a layer, not the timeline: frames are inserted, removed, moved, cut, pasted, marked and tweened on a locked layer, as in Animate. In the Timeline each frame is a cell: a short tick at its foot (no line through the whole row, and no shading of every fifth frame), a dot on the first frame of a keyframe (hollow when the keyframe holds nothing) and a box on the last frame of a held keyframe, as Animate draws them. A keyframe marked with a color has its dot in that color, larger and ringed in black, and a band of the color along the foot of its frames, so keys, breakdowns or passes can be told apart at a glance. The ruler numbers frame 1 and then every fifth frame, every tenth or further apart when the frames are too narrow for that, with a taller tick on each fifth frame. A drawing's keyframes are a light grey, an instance's a cool grey, a picture's a warm one, a motion tween soft blue and a shape tween soft green, so the black marks read on either theme; the active layer's row is tinted only faintly over its frames. Dragging a keyframe by its body moves it, along its row or onto another layer's row, and dropping it over frames that hold something replaces them: a keyframe it covers goes, one it cuts keeps the frames either side, and the frames it left are empty, as one undo step; a press inside frames selected with Shift-click drags all of them, keyframes and the gaps between, the same way, and they stay selected where they land; Alt held as it is let go copies what is dragged instead of moving it, as in Animate; dragging its right edge lengthens or shortens it, and a length that would run into the next keyframe is refused. Dragging a layer by its name moves it up or down the stack: a line shows where it will land, a folder takes everything in it along, and a drop just under an open folder puts the layer in it while a drop under a folder's last layer takes it out, as one undo step. A right click on the stage picks the shape under the pointer (unless it is already selected) and opens a menu with Cut, Copy, Paste, Paste in Place, Duplicate, Delete, Group, Ungroup, Break Apart, Convert to Symbol, Convert to Bitmap, Select All, Deselect All, Undo, Redo and the zoom commands; on empty stage it clears the selection first. In the Timeline a layer is renamed by double clicking its name, which becomes a text box (Enter keeps the name, Escape drops it, an empty name is refused). A right click on a layer's name opens its menu: Rename, Hide or Show, Lock or Unlock, Transparent and an Opacity slider, Show All, Lock Others, Hide Others, Hold Last Drawing, Duplicate Layer, Convert Layers to Symbol, Mask, Motion guide, Move up and down, New layer, New folder and Delete. Hold Last Drawing, a tick, keeps the layer's last keyframe on show past its end until something new is drawn or a blank keyframe ends it; new layers do not hold, so each keyframe shows for its own frames. It is one undo step, and dimmed on a folder, guide or camera. Lock Others and Hide Others leave the layer, the folders it is in and (for a folder) what it holds as they need to be to work on it, and each is one undo step, or none when nothing changes; Duplicate Layer puts a copy (`Layer 1 copy`, then `copy 2`) with its own elements just above and makes it the active layer, a folder with everything in it; the camera's layer and a layer of bones are not duplicated (`flare_editor::layer_ops`). Convert Layers to Symbol moves the layer (a folder with everything in it), frames, tweens and folders as they are, into a new Graphic symbol named after it (`Layer 1`, or `Layer 1 2` when that is taken; rename it in the Library), and one layer of that name takes its place with an instance of the symbol from the first frame to the layers' last, so nothing moves on the stage; their sounds stay in the scene on that layer (`flare_editor::layers_to_symbol`). Ctrl (Cmd on a Mac) and a click on a layer's name adds it to the layers picked or takes it away, Shift and a click picks every layer from the active one to it, and their rows are lit; Delete Layer then deletes them all as one undo step, leaving one layer when every layer was picked. To convert several layers to one symbol, put them in a folder first. A transparent layer, as in Animate's Layer Properties, is one the stage draws see-through so a rough under it can be drawn over: Shift with a click on its eye, or Transparent in the Properties panel's Layer tab, sets it to 50%, and the tab's Opacity slider sets any amount (applied when let go, one undo step). Its eye is drawn half bright. The layer is faded as one sheet (its strokes do not show its own fills through them), and each transparent layer is a sheet of its own, so one at 50% over another at 50% still shows the lower one through it (`DrawnShape::sheet`), a transparent folder fades what it holds, and a symbol inside fades with it; exports, Test Movie and published files always draw it whole. It is kept in a `.flare` project; XFL has no place for it, so a `.fla` save says so and the layer opens opaque (`Layer::view_opacity`, `flare_render::render_stage_viewport`). There is no rename box in the timeline's toolbar. A right click on the frames picks the frame under it (unless it is inside the frames already selected) and opens the menu for frames: Insert Frame, Insert Keyframe, Insert Blank Keyframe, Clear Keyframe, Remove Frames, Mark Keyframe, Create Motion Tween, Create Shape Tween, Cut, Copy, Paste, Select All and Reverse Frames. Mark Keyframe opens a list of eight colors (Red, Orange, Yellow, Green, Cyan, Blue, Purple, Pink, each with a dot of it) and No Mark: the choice marks the keyframe under the playhead, or every keyframe the selected frames touch, as one undo step. It is dimmed on a locked layer, a folder, or frames with no keyframe. A mark is only for the timeline: it is kept in a `.flare` project and changes nothing in the picture or any export; XFL has no place for it, so a `.fla` save says so and the keyframes open unmarked (`FrameSpan::mark`, `flare_editor::frames::mark_keyframes`). A keyframe moved, copied or lengthened keeps its mark; a keyframe made from it with Insert Keyframe or Convert to Keyframes starts unmarked. Copy Frames and Cut Frames take every layer a box selected, and Paste Frames puts the first onto the active layer and the others onto the layers under it, making new layers (named after the ones copied) when there are not enough. The clipboards belong to the window, not the tab: what is copied in one document is pasted in another, and the symbols, pictures and sounds it needs from the first document's library come with it in the same undo step (`flare_editor::carry`; a symbol whose name is taken is numbered, a picture the document already has is shared). Edit > Copy, Cut and Paste follow the same focus as their keys. Cut Frames takes the frames out, so what follows moves left; Select All Frames selects the active layer's frames (the selection holds one layer); Reverse Frames needs whole keyframes selected. After a click among the timeline's frames, the plain Copy, Cut and Paste keys (Ctrl/Cmd+C, X, V) act on frames as Copy, Cut and Paste Frames do (Paste puts frames back only when frames were copied last). What was copied on the stage is pasted by Paste onto every frame selected there instead (with none selected, the frame clicked), each copy where the original was, so lines copied on one frame stay in the same place across all of them: copy on the stage, Shift-click or drag over the frames, press Ctrl/Cmd+V. A frame with no keyframe gets one, and a keyframe that starts on those frames takes one copy, which every frame it holds shows, past the selection too: the frames after it are not made keyframes of their own. A keyframe held from before them is split at the first selected frame, as drawing there does, so the frames before keep what they showed; one undo step takes it all back, and a tween or a locked layer refuses it. Edit > Paste in Place does the same while frames are selected and the timeline was clicked last. Delete or Backspace takes empty frames out: on an empty frame between keyframes, or on selected frames that all show nothing, the keyframes after them move up and the gap closes, as one undo step. A click on the stage points those keys back at what is selected there. Insert Keyframe and Insert Blank Keyframe on an empty frame between keyframes hold the keyframe before up to it, and Remove Frames there takes the empty frame out.

## Documents and tabs

A window holds several documents as tabs above the stage; when there are more than fit the strip scrolls (the wheel turns it, and the tab you switch to or make is brought into view) and the new-document button stays beside it. One is edited; the others are parked whole and swapped in when their tab is chosen, so each keeps its own history, selection and view. The person's tool, colors, settings and panel layout stay with the window, not the document. Open (which takes a Flare project, a `.fla`, an `.xfl` or an XFL folder's `DOMDocument.xml`, and a `.swf`, as Animate's does for its own files: Animate's Import is for pictures, sound and video) and New open in a tab of their own, except that a blank untouched document gives way to what is opened. Revert reloads in the same tab, from the file the document lives in (the `.fla` too). Closing a tab with unsaved work asks first, in a box over the window: Save (writes the document in its own format, asking where for an untitled one, and closes the tab once it is on disk; if the place is not chosen the tab stays), Don't Save (closes it and drops its recovery copy) or Cancel (Escape does the same). Closing the window (its close button, the system's, or Quit) asks the same question in the same box about each tab with unsaved work in turn, bringing that tab forward first; the app closes once none is left and no file is still being written, and Cancel, or a Save whose place is not chosen, keeps it open. Autosave and crash recovery cover only the document on show for now.

Save formats, as in Animate: an animator can work without ever making a `.flare` and send the file to somebody who uses Animate. **File > Save As** offers Flash Document (`.fla`, first and the default), uncompressed Flash Document (`.xfl`) and Flare project (`.flare`); the ending of the name decides the format, in any case, and only the last ending counts (`a.flare.fla` is a `.fla`). A name with no ending, or an ending that is none of the three (`drawing.v2`, `movie.swf`), gets `.fla` added. The dialog starts from the document's own folder and name, or `Untitled.fla`. An `.xfl` is a folder, as in Animate: saving `dir/a.xfl` writes the folder `dir/a/` holding `DOMDocument.xml`, `LIBRARY/` and the stub `a.xfl`, and the document is then `dir/a/a.xfl` (a folder that came with another stub name keeps it); a folder that is already an XFL document is replaced in place, and any other existing folder of that name is refused. **File > Save** writes the document back to the file it lives in: a document opened from `x.fla`, `x.xfl` (or its folder, or its `DOMDocument.xml`, which all name the same stub) is saved back to it with no `.flare` made; one opened from `x.flare` stays a project; a new document asks Save As. Opening a `.fla` or `.xfl` does not make the document unsaved; the window title and tab show the file's real name and ending (`x.fla`), with `*` when unsaved, and the Recent list holds `.fla` and `.xfl` paths, which reopen through the normal Open. The file is replaced only by a whole new one written beside it (a read-only file, a full disk or a folder that cannot be written leaves the old file as it was, says why in the status line and keeps the document unsaved), and the work is done off the UI thread. A movie (`.swf`) or an Animate file Flare could not keep whole (a pre-CS5 binary `.fla`, one over the size cap) opens as an unsaved project and asks Save As; a pre-CS5 `.fla` is never overwritten. Autosave writes the same recovery snapshot (a `.flare`-format file in the recovery folder) for any document, and a recovered document is unsaved work with no file until it is saved. After a save to `.fla` or `.xfl` the status line says what was written, and the Output panel lists it: `Saved x.fla (unchanged original)`, or `Saved x.fla (3 of 14 files rebuilt, the rest carried over as they were)` with the names of the rebuilt files, plus, when the format cannot hold something Flare has (cubic curves approximated, sounds not written, a translucent background written opaque), the count of such notes and each one. In the browser build Save and Save As are a download with a name prompt (the last name offered again), and Publish downloads each format under the name of the file last opened or saved; `.fla` is the default, `.flare` is a choice, and `.xfl` is saved as a `.fla`, which holds the same files.

## Pasteboard

As in Animate, the stage is only the part of the scene that is published. Around it is the
pasteboard, where artwork can be drawn, moved, selected and picked from like any other: a shape
that crosses the stage edge shows whole, and one wholly off the stage stays in the scene. The
editor renders everything on screen over nothing, and paints the stage color under that picture
on the stage alone, so the pasteboard keeps the panel's own grey (`workspace/render.rs`). The
pasteboard reaches twice the stage's longer side past each edge (`flare_ui::view::pasteboard`);
the pointer stops there, so nothing is drawn where it could never be seen. Publishing, export,
Test Movie and thumbnails still show the stage only. View > Hide Pasteboard (Animate's View >
Pasteboard, Cmd/Ctrl+Shift+W, and the dashed-frame button in the stage bar) cuts the view to the
stage to show what will publish; looking through the camera does the same, since the camera sees
only its frame. The Eyedropper takes the stage color only on the stage; on bare pasteboard it takes
nothing.

## Outline colors and Outline Mode

Every layer has a color chip at the right edge of its label (the outline column): its own color if
it was given one, otherwise one of eight by position. Shift and a click on the chip cycles the palette as one
undo step. The color is kept in `.flare` files and in XFL (`DOMLayer color`). A plain click on the chip
draws that layer as outlines on the stage at once, as in Animate. View > Outline Mode
draws every shape as a one-pixel line in its layer's color with no fills and ignores masks, so
everything can be found; the evaluated frame carries each shape's layer color for this
(`DrawnShape::outline`). A mask layer itself is not drawn, so it has no outline yet.

## Still to make familiar from Animate 2024 (Linux reference)

a Color panel with a fill-type dropdown, hex
field and HSB/RGB modes; a Library with a preview, search and a linkage column; a zoom dropdown
and a close button on the document tab.

## Color picker

Every color is picked with Flare's own picker (`flare_ui::color_picker`): the Color panel, the
fill and stroke squares in the tool strip, the swatches in Properties, the stage and new-document
backgrounds and the onion skin tints. A square sets saturation (across) and brightness (up) for the
hue in hand; under it a track for each of hue, saturation, brightness and alpha has its number
beside it (degrees for the hue, percent for the rest), which can be dragged or typed, and the red,
green and blue are numbers from 0 to 255 under them. The numbers are counted over the sRGB values,
as Animate's and most painting programs' pickers do: pure red is 0°, 100%, 100%. egui's picker,
used before, had tracks with no numbers on them. The letters and names are in the interface's
language; a hue is kept through a trip to grey or black, which have none. X swaps the fill and
stroke colors, as the swap button under the color wells does; the Paint Bucket is W and S is
Modify > Shape > Smooth (the Ink Bottle and the Mirror have no letter until one is given).

Over the picker the fill has a type, Solid, Linear or Radial, as Animate's Color panel has. A
gradient shows as a ramp with a marker under it for each colour stop (`gradient_ramp.rs`): a
click on a marker picks the stop whose colour the picker, the hex field and the swatches set, a
click on the ramp adds a stop in the colour shown there, and a marker between the ends drags
along, or down off the ramp to take it away. With a drawing selected, a colour chosen here, in
the wells or from a swatch repaints it at once (`paint_follow.rs`, `flare_tools::paint::recolor`):
its fill takes a changed fill or gradient, keeping where the shape's own gradient lies when it is
of the same kind, and its line a changed stroke colour; a drag in the picker is one undo step.

The Gradient Transform tool (F, in the Free Transform slot) shows the selected shape's gradient
over it: a straight one as a line with a square at each end and a round handle in the middle, a
radial one as its circle with a round handle at the centre and a square on the rim. A square sets
where that end is, which sets the gradient's length and angle together; the round handle moves it
whole (`flare_tools::paint::gradient_transform`). A press away from the handles picks what is
there. A drag is one undo step, and Escape takes it back.

## Movie Explorer

Window > Movie Explorer opens a panel that can be docked like the others: the movie as a tree of its
scenes, the layers of each, and the keyframes of each layer with what each holds (a shape, a symbol
by its name, a bitmap, a camera, the bones of an armature). The library's symbols are listed below
with their kind and how many instances use each. The search at the top keeps the rows that lead to
a match. A double-click on a keyframe makes its layer the one drawn on and goes to its first frame.
The tree is `flare_editor::explorer`; `flare info --tree` and the MCP `movie_outline` tool print it.

## Lasso Fill

The Lasso tool's option Fill the loop changes what a finished loop does: with it on, the area the
loop encloses is filled with the fill colour as one new shape on the layer being drawn on, and
nothing is selected; with it off, the loop selects what it holds, as before. A loop that encloses no
area says so and changes nothing. The fill is `flare_tools::lasso::fill`, which draws the loop's
points as the Polygon tool draws its corners.

## Gradient Transform

The Gradient Transform tool (F) has a cell of its own. Press on one of the handles of the selected
shape's gradient, or of its picture fill, and drag it: a gradient's two ends move (a radial one's
centre and the point on its edge), and a picture's origin moves with it. The fill is drawn with the
move as the drag goes, and the release is one undo step. A press on another filled shape selects it.
The colours, stops, spread and picture are kept. The geometry is `flare_tools::gradient_transform`.

## Combine Objects

Modify > Combine Objects has four operations on the selected filled shapes of one keyframe: Union
makes one shape covering every area, Intersect the area they all share, Punch cuts the top shape out
of the shapes under it and removes the top, and Crop keeps, of the shapes under the top one, only what
lies inside it, and removes the top. The top is the shape highest in its keyframe. The result keeps
the paint of the shape it is made from and loses its line. Each operation is one undo step; a
selection it cannot combine says why in the status line. The geometry is `flare_tools::combine`.

## Find and Replace

Edit > Find and Replace opens a panel (the Find and Replace pane, which can dock like the others).
Choose what to find (text, a font, a colour as RRGGBB or RRGGBBAA, or a symbol by its name or id),
the replacement, and where to look (the current scene and the symbols it uses, or the whole
document). Find lists the matches with the text round each; Replace This changes the match picked,
and Replace All changes every match, each as one undo step. A replacement is laid out again on the
text worker, so a font that is not on the machine waits for it as text does elsewhere. The engine is
`flare_editor::find`, the same one `flare find` and the MCP tools use.

## Width

The Width tool is in the "…" (More tools) list, where Animate keeps it (`workspace/tools/width.rs`, drawn by

Shape hints (Modify > Shape > Add Shape Hint, Ctrl+Shift+H; Remove All Hints; and Remove Hint in the stage's menu on a dot) work on the shape tween at the playhead, as `flare_tools::hints` defines them (`workspace/shape_hints.rs`, drawn by `shape_hints_view.rs`). A hint is a lettered dot: on the tween's first frame its start point shows, and on the frame it ends on its end point, under the selection tools only. A dot is rose while it is not on an outline, amber once placed on the first keyframe and mint once placed on the last. Dragging a dot moves it to where it is let go, snapped to the outline, and a press that does not move changes nothing; each change is one undo step. Hints are the points Animate's shape hints are, see [decisions/SHAPE-HINTS.md](decisions/SHAPE-HINTS.md).
`assets/ui/icons/tool-width.svg`). It has no letter key: U is the Ink Bottle here. The stroke the tool works on (the one selected, or else the bottom element of the active layer at this
frame) shows its width points: each is a cross-section across the stroke, with a
diamond handle on either side and a dot on the line. A press on a handle and a drag sizes the stroke there,
both sides together keeping their difference, and Alt sizes one side alone; a press on a dot slides the
point along the stroke; a press on the stroke elsewhere adds a point there, sized by how far the pointer is
from the stroke. While the button is held the stage shows the stroke as the release would leave it, made
with the very batch the release commits, so what is let go is what was shown. Each drag is one undo step.
Delete takes the chosen point away, and a stroke left with no points is one width all along. The Tool tab
offers the built-in profiles (Uniform, Taper both ends, Taper start, Taper end, Bulge, Pinch), which apply to
every stroke selected, or to the one the tool works on, as one step. Saved profiles of one's own are not
built. A stroke's widths are factors of its own width, so changing the width in Properties scales the whole
profile, and a stroke that varies is drawn as the outline it makes, filled in its colour.

## Asset Warp

The Asset Warp tool has a cell of its own in the strip (its icon is the house-style drawing in
`assets/ui/icons/tool-asset-warp.svg`). A click on the stage pins the selected shape or bitmap, or else
the bottom element of the keyframe on the layer being drawn on, at the place clicked: the pin is
placed where it stands, so nothing moves yet. A press on a pin (within a few stage units) and a drag
moves that pin, and the element bends toward it while the button is held, drawn from the same edit
the release commits. A press elsewhere places a new pin there and moves it, as one undo step. The
pins show as small white dots over the element, the one last chosen ringed in orange; Delete takes the
chosen pin away (with no pin chosen, Delete deletes the selection as usual). The geometry and the
edits are `flare_tools::warp`; the bend is `flare_document::warp`.

## The Magnet

The Magnet (in the Selection cell, under Subselection) bends line art by pulling it, after
OpenToonz's Magnet: drag near a line or shape and every point of it within the circle drawn
around the pointer moves with the drag, the point where the drag started all the way, the rest
less the farther they are, those at the circle's edge not at all. A line with too few points to
bend smoothly (a straight line has two) gets points added along the stretch in the circle first,
up to the segment limit. With shapes selected only they bend; otherwise the shapes on the layer
being drawn on. The stage shows the pull while the button is held, made with the batch the release
commits, and the release is one undo step (`Bend the line`); Escape drops it, and a pull that
reaches nothing says so in the status bar. The size of the circle is in Properties, 2 to 1000
pixels (40 to start). The geometry is `flare_tools::magnet`, which the command line and the MCP
server use too.

## Grid

In Grid settings, turn off **Show grid over artwork** to put grid lines between the stage background
and the artwork. **Snap px** limits snapping separately on each axis to a distance of 1 to 32
screen points. Zero always snaps. Reset grid restores zero and puts the grid on top.

View > Show Grid, or the grid button in the stage's bar, draws lines over the stage. The arrow just
after the grid button opens the grid's settings, as Animate's Edit Grid has them: Show grid, Show
grid over artwork, Snap to grid, Horizontal spacing and Vertical spacing (each 1 to 500 units, 20
to start, as slider rows with their numbers), the color and Reset grid. The color is automatic to
start: grey as Animate's is,
dark on a light stage and light on a dark one, so the grid shows on any background; untick
Automatic color and the swatch beside it picks any color, with its opacity. Preferences has the
same spacing and color, and they are kept with the preferences (a file from before the two
spacings has one for both). Lines closer than six screen points are not drawn, across and down
apart. Snap to Grid rounds the points the drawing tools place, and moves, to the grid, each way on
its own spacing.

## Guides

Drag from the top or left ruler to pull a guide onto the stage; drag a guide to move it, or back
onto a ruler to remove it. View > Hide Guides hides them and Clear Guides removes them all. With
Snap on, points placed by the pen and the shape tools snap to a guide within six screen pixels.
Guides belong to the view of one document tab and are not saved in the file (at most 200).
Points placed by the shape, pen, Ruler and Mirror tools are pulled onto a guide whether or not the
grid is on.

## Snap Align

View > Snapping > Snap Align (off to start, as in Animate) makes a selection line up while the
Selection tool moves it. As the selection's box comes near the edge or the centre of other artwork
on the frame, the move is pulled onto it, one axis at a time, and a magenta guide line runs across
the stage from the box to the artwork it lines up with, for as long as the drag lasts. Nothing is
drawn when nothing lines up, and the release is one undo step. View > Snapping has the options:
Align to Edges and Align to Centers (both on to start), and the reach, Must Be Close (3 screen
pixels), Normal (6, the start) or Can Be Distant (12). The options are the editor's preferences,
kept with the preferences and never in the file. Only the edges and centres of the artwork on
visible layers of the frame are lined up with; folders, guide and camera layers and masks are not.
A selection moved by the arrow keys is not pulled (the arrows move a set amount). Snap Align
works with Snap to Grid too: a line-up wins over the grid, and the grid rounds the move when no
line-up does. It is not built yet for the Free Transform handles, where scaling or skewing does not
line up. The design is in [decisions/SNAP-ALIGN.md](decisions/SNAP-ALIGN.md).

## Menu bar

The menus are Animate's, in its order: File, Edit, View, Insert, Modify, Text, Commands, Control,
Window, Help (Debug is for ActionScript and is left out). A command sits where Animate keeps it, taken
from Adobe's Help pages: File > Import and Export, Publish Settings and Publish; Edit > Timeline
(Remove, Cut, Copy and Paste Frames, Select All Frames); Insert > Timeline (Layer, Layer Folder, Frame, Keyframe, Blank
Keyframe) with Create Motion Tween and Create Shape Tween beside it; Modify > Timeline (the layer
commands, Clear Keyframe, Convert to Keyframes, Reverse Frames) and Modify > Transform (Flip, Rotate, Scale, Envelope, Distort, and Flare's
Mirror Copy); Control > Test. There is no Tools, Layer or Timeline menu, because Animate has none: the
tools are picked from the tool strip or by their keys (listed in Help > Keyboard Shortcuts), and
Home is the house in the top bar. Planned commands stay in their Animate places, dimmed. New
commands are put where Adobe puts the nearest one, not in a menu of Flare's own.

The Rotation tool (under the Hand, as in Animate; key D) turns the view of the stage, never the
document: drag on the stage to turn it about the panel's center (Shift: in steps of 15 degrees),
double-click to set it upright. Tapping Alt alone (Option on a Mac) picks it and shows its dial at
the foot of the stage: drag the needle to point where the top of the stage should be, step 15
degrees either way, type an angle, or set it upright; a second tap, Escape or another tool puts
the dial away and the tool held before back in hand. A turn is a quick look, as with Animate's
spring-loaded tools: once a drag on the stage is let go, or a double-click has set it upright, the
tool held before the Rotation tool is back in hand (the dial closes with it); a click that turns
nothing leaves the Rotation tool in hand. The Hand does not spring back: it stays in hand after a
pan, because crossing a large stage takes pan after pan (`workspace/tools/hand.rs`). Holding the Space
bar lends the stage the Hand whatever tool is picked, as in Animate: a drag pans while the bar is down
and the tool comes back when it is let go; after a click in the timeline's frames the bar plays and
pauses instead, as Enter does. A double-click on
the Hand's button in the tool strip shows the stage at its real size, 100%, centered, keeping any turn.
The zoom field in the stage bar changes the zoom only when it is dragged or typed in: it never pulls
the zoom it shows into its 5% to 3200% by itself, and no zoom is worked out while the stage panel has
next to no size, as when the window is minimized (that had zoomed the stage to the limit, seen as a huge
zoom when the window came back). The Hand, the
Rotation tool and the Zoom tool only look: picking one lets go of the selection, so no selection
box is left over the drawing while the view moves, and a right click with one (a two-finger tap
on a trackpad, or a pen's side button sent as a right click) picks nothing.

A double-click on a symbol instance with the Selection tool edits the symbol in place, as in
Animate: its artwork stays where the instance shows it, at the instance's size, and the rest of the
frame shows faded (35%) underneath, as one sheet (the faded layer's view opacity, so what overlaps in
it does not show through itself), so a drawing can be made against what is around it; a
double-click on empty stage goes back. The symbol is still edited in its own units, in its own
scratch document, so nothing about how it is kept changes: the placement is the view's (where the
symbol's origin falls on the stage and how large one of its units shows), and the stage is drawn from
a document made for the view with the parent's frame as a faded layer under the symbol's
(`workspace/in_place.rs`). A turn, mirror, stretch or slant of the instance is kept: the stage
paints the symbol at the instance's size, then maps the picture and what the tools draw over it by the
rest of the instance's matrix about the symbol's origin (`flare_ui::view::warp`), and reads the pointer
back through it, so the symbol looks and is drawn on exactly as the instance shows it. Instances of the same symbol in the faded frame are
blank while it is edited. Leaving gives back the parent's frame the playhead was on. Edit Symbol
and the Library open a symbol on its own, its origin at the stage's corner, as before.
A tap is a press and release within half a
second with nothing else pressed (`flare_ui::tap::ModifierTap`), so Alt-click, Alt-drag and Alt
chords keep their meaning. While the view is turned the stage bar shows the angle (a click sets it
upright), the grid and guides turn with the stage, the rulers stay along the screen without
numbers that would no longer line up, and guides are not dragged out of or along them; the text
being typed turns with the stage while its invisible field stays upright.

Shortcuts the person changed are kept across versions: a saved shortcut file that a newer Flare
would refuse (a key it now gives another command by default, or a command it no longer has) keeps
every change it can, the person's key winning over the new default
(`ShortcutMap::from_json_or_default`); only a file that cannot be read at all gives the default set.

Help > Keyboard Shortcuts has a search field over the list: words find commands by their name in
the interface language or their id (`save as`), and keys find what they run (`cmd+s`, `⌘⇧S`,
`shift+f5`, or a modifier's name such as `option`). The matching is `flare_menubar::ShortcutQuery`,
which the command line and MCP server use too. A command or tool can have several shortcuts, up to
four (`MAX_KEYS_PER_COMMAND`): each row lists its keys one by one, a click on one (marked ×) takes
it off and leaves the others, Change replaces them all with the next keys pressed, and Add gives
the command one more. The first is the one its menu item shows; every one of them runs it, with a
native menu bar too (the menu registers the first, the workspace reads the rest). A tool's key is a
letter or digit alone or with Shift. Keys another command already has are not refused: Change, Add
(or Reset, for the set's own keys) takes them from that command, which keeps any other keys it has,
and the editor says which command lost them (`ShortcutMap::bind_taking`, `add_key_taking`,
`reset_taking`). So the map still never holds two commands on one key. The Magnet has no letter of
its own, since every free one is taken in a built-in set, but can be given one.
Help > Find a Command (Cmd/Ctrl+Shift+P, a key Animate leaves free) is a command palette, which
Animate does not have: a field near the top of the window that finds any menu command, with keys
or without, by its name in the interface's language, its id or its keys, as the shortcut list's
search does (`ShortcutMap::find_commands`). Up to 12 are listed with their keys; the arrows choose
one and Enter or a click runs it. A command that cannot run now is listed dimmed and does nothing.
Escape or a click outside closes it. It only reaches commands the menus have.

Import from Animate… reads Animate's own shortcut file (`Shortcuts/<set>.xml` in Animate's
settings folder, at most 512 KiB) onto Animate's set: each binding of a command Flare has is
taken over, taking the keys from any command that had them (a second key for one command is kept
beside its first), and the rest (a command Flare does not have, a key code not yet matched against
Animate's menus, a modifier not understood, a fifth key for one command) is listed in Output with
the reason. A file that is not XML, declares a
document type, nests too deeply or holds more than 4096 bindings changes nothing.

Over the stage the pointer is the tool in hand (`workspace/tools/stage_pointer.rs`). The Brush, the
Pencil and the rubbing Eraser show only their tip: the outline of what they lay down, at its size,
never smaller than a few screen points. A tool whose icon has a point where it acts (Paint Bucket, Ink
Bottle, Eyedropper, Pen, Subselection, Hand, Zoom) is drawn as the pointer with that point on the
spot. Every other tool shows a fine cross on the spot with its icon beside it, so the icon never
covers where a click lands. The Selection tool keeps the system arrow, which is its icon; over merged
drawing that is not selected it shows a small corner beside the arrow where a press would move the end
of a line or a corner (`pointer-corner`), and a small curve where a press would bend the line
(`pointer-curve`), as Animate does. A pointer the stage chose for what a press would do (a guide's grip, a Free Transform handle) wins over the
tool's.

## Tweens

Insert > Create Classic Tween (internally the motion tween, `Tween::Linear`) works as Animate's
classic tween, on the selection or, with nothing selected, on what
the active layer shows at the playhead. A symbol instance tweens as it is. A drawing alone in its
keyframe is made a Movie Clip first (Symbol 1, Symbol 2 and so on, its registration point in its
middle so it scales and turns about its centre; the status bar says so), and a keyframe one frame
long gets a second of frames to move over (the frame rate, at most 240), or up to the next keyframe
if that is sooner. All of it is one undo step. Then the instance is moved, scaled or turned part of
the way along: that starts a keyframe there holding the pose the tween showed, changed, and the tween
runs on from the earlier keyframe to it and from it to the next, so a ball is dropped by going to the
frame it lands on and dragging it down, and made to pop out by scaling it up a few frames in
(`flare_tools::free_transform::own_held`). A layer under a motion guide is not split, since its tween
follows the guide from end to end; a change there changes the keyframe. Several things in one
keyframe (a drawing of many strokes, or drawings and symbols) are made one Movie Clip first, as
Animate's Classic Tween does, and that tweens; the tween goes on the layer picked in the timeline,
even when something on another layer is still selected. The instance moves, scales and turns toward the next keyframe's
instance of the same symbol (a motion guide above it steers the path). Insert >
Create Shape Tween works on a selected shape, which turns into the next keyframe's shape: the
outlines are matched contour by contour (the shorter is split until the counts agree, a closed one is
turned and flipped to the nearest start), and colors, gradients, stroke widths and fills are
blended; a contour with no partner shrinks to its middle or grows from it; a stroke that only one
shape has fades. A tween that cannot be built (a closed outline against an open one, or more than
256 contours or 4096 segments) holds the first shape. Each command removes its tween when chosen
again. The Properties panel has the same two switches and an **Ease** button that names the tween's
ease (Classic, Linear, Hold, a preset such as Back Out, Custom, or Separate) and opens **Edit
Ease**; while the ease is Classic a slider from -100 (starts slowly) to 100 (ends slowly) sits under
it, the curve a blend of a straight line and a quadratic, exact at the ends and at both extremes but
not checked against Animate's. A tweened span is drawn blue (motion) or green (shape) with an arrow
in the timeline.

Edit Ease (`workspace/panels/ease_editor.rs`, drawn by `ease_curves.rs`) is Animate's Custom Ease
in one window. On the left the presets are drawn as their curves: Classic, Linear and Hold, then
Sine, Quad, Cubic, Quart, Quint, Expo, Circ, Back, Bounce and Elastic, each In, Out and In-Out; a
click puts one on the tween. On the right the tween's curve is drawn large, time across and change
up, with room below 0 and above 1 for Back and Elastic. Its two handles are those of a cubic Bézier
(as CSS's `cubic-bezier`); dragging one makes a custom ease, starting from handles that draw the
current ease or come close (a classic ease's draw it exactly), and the release puts it on the
tween. Back has its overshoot, and Elastic its spring and period, as sliders under the curve, and with
**Preview** ticked (it starts off) a ball runs along a track as the tween will. With **One curve for all properties** off, the position,
the rotation (with the slant), the scale and the color each ease by a curve of their own, chosen by
their tabs, as Animate's separate custom eases (`PropertyEases` on the keyframe, `flare-eval`'s
`tween::Progress`); parting them starts each on the curve they shared. Every pick, finished drag or
switch is one undo step. `flare tween set-interpolation --property` and the MCP tool
`set_interpolation` with `property` set the same.

## Free Transform

The selection's frame has eight square handles that scale it (Shift keeps the proportions at a
corner; Alt on an edge skews), and off each corner a round rotate knob on a short stem, out along the
corner's diagonal, three and a half handle radii away (about 28 points at any zoom): turning has a
target of its own, clear of the square that scales, as Glaxnimate keeps the two apart
(`flare_tools::free_transform::handles::rotate_knob`). As in Animate, a press just outside a corner
turns too, and the pointer shows a turning mark wherever a press would turn. Shift snaps a turn to
steps of 15 degrees. The knobs are hidden while a drag is held.

The pivot, Animate's transformation point, is the small white circle the selection turns about:
the middle of the frame at first. Dragging it puts it anywhere, inside the frame or out. A single
instance keeps its own, in its symbol's space, so it moves, turns and scales with the instance,
is saved with the project and is one undo step (`Instance::pivot`, `flare_tools::pivot`). A
drawing that is not a symbol, or several things selected together, get a temporary one: it stays
while the same things are selected, goes along when they are moved or transformed, and is gone
once the selection changes. Scaling still holds the opposite handle still, as before.


### Envelope and Distort

Modify > Transform > Envelope and Distort (the two modes Animate's Free Transform has beside its scale, rotate and skew) lay a shape of handles over the selected shapes and pick the Free Transform tool, which then shows those handles in place of its box. An envelope is a mesh of sixteen handles: squares move a corner and the circles either side of each corner move its tangent (the sides bend as the curve between the corners does), and the inside follows the boundary as a smooth patch does. A distortion is a frame of four corner squares and four side circles: a corner moves alone, Shift with a corner tapers it (its neighbour along the drag goes the other way by as much), and a side's circle moves its two corners. The shape bends as the handle is held, from the batch the release would commit (what is let go is what was shown); each release is one undo step. The handles are not kept in the project: the bend ends when the selection changes, another tool is picked or any other edit is made, including an undo, and the shapes stay as they were bent. Gradient and picture fills stay where they were, unless a distortion's frame is a parallelogram, when they move with it exactly; the status bar says how many stayed. Symbols, bitmaps and groups must be broken apart first. Interface text is in every language.

## Subselection

With the Subselection tool the points of the selected drawing are small squares; a click on one
chooses it and dragging moves it. A curved stretch on either side of the chosen point shows its
handles: a line from the point to a round dot for each. Dragging a dot bends the curve; where the
point is smooth (its two handles in line) the other handle turns with it and keeps its length, and
Alt as it is let go breaks the point into a corner, as in Animate. Each drag is one undo step
(`flare_tools::subselection::move_handle`).

## Smoothing a drawing

A selected drawing that is not a symbol or group (one shape, or several) is smoothed with
Modify > Shape > Smooth, the Smooth button in the Selection and Lasso tools' options, or the Smooth
button under its fill and stroke in Properties > Object, each press smoothing a little more. A
part of a drawing too small to soften (a sliver of two points a cut can leave) stays as it is, and
the rest is smoothed.

## Asset Warp and Bend Line

Asset Warp and Bend Line share the cell after the Eyedropper (`workspace/tools/warp.rs`, drawn by
`warp_view.rs`). A click on artwork puts a deformer on it (picking either tool with one thing
selected puts it on that at once): Asset Warp a grid of the columns and rows
set in Properties (4 by 4 to start), Bend Line a straight line of the points set there (4 to start)
through the middle of the artwork along its longer side. It goes on the symbol instance clicked, in
the symbol's space, so it follows the instance wherever a tween takes it; a drawing that is not a
symbol is made a Graphic symbol first, as Convert to Symbol would, so its parts bend as one. With
"Whole keyframe" on, it goes on the keyframe instead, in the layer's space, and bends everything the
keyframe holds together, a character of several symbols included. A click on a frame the artwork is
only held on, or part of the way through a motion tween, starts a keyframe there first, holding what
the frame showed, so each pose is a keyframe of its own. Making the keyframe, the symbol and the
deformer is one undo step.

The grid or the line is drawn over the stage bent as the artwork is: a grid's rows and columns, a
bend line's curve, in the selection blue with a dark edge, and its points as white handles (squares
for a grid, circles for a line). Dragging a point moves it as far as the pointer goes; the stage
shows the bend while the button is held, made with the very batch the release commits, and the
release is one undo step. Where a bend line turns tighter than the artwork is thick, the inside folds
to a crease where its two sides meet, as a bent strip of paper does, instead of rounding into a hole
(`flare-document` `deform/bend_fold.rs`). Straighten in Properties puts the points back at rest and Remove takes the
deformer off. A motion tween goes from one keyframe's pose to the next, so squash and stretch is a
grid on two keyframes and a tween between them.

While a deformer is being edited, the tool's options list ready-made poses (`GridPreset`,
`BendPreset`): Squash, Stretch, Lean left, Lean right, Bulge and Pinch for a grid (squash and
stretch keep the base where it is), and Straight, C, Reversed C, S and Z for a bend line. Each poses
the deformer from its rest pose as one undo step, so it tweens with the deformer's other keyframes.
A bend line's point clicked is the one being edited (drawn filled), and the options say how the line
passes it, as a pen path's anchors do: Auto (smooth on its own, the curve through its neighbours,
as every point starts), Corner (straight on both sides), Smooth or Cusp. A Smooth or Cusp point
shows its two handles on the stage, lines to small diamonds, to drag: a smooth point's two stay
opposite, a cusp's go each its own way. Giving a point handles starts it with the ones the curve
already had there, so nothing jumps. The kinds and handles are kept in a `.flare` project and tween
with the points (`BendVertex`, `flare_tools::deformer::{apply_preset, set_vertex_kind,
move_handle}`).

## Bones

The Bone tool (in the "…" list) links symbol instances as Animate's does: drag from one instance to
another and a bone joins them, both leaving their layer for a new armature layer just above it
("Armature_1"), whose frames are poses and are drawn green in the timeline. A drag from an instance
already in an armature adds a bone below it; letting go over nothing says so. The joints go in the
middle of each instance. The bones of every visible, unlocked armature are drawn over the stage as
pale wedges with a circle at each joint, the one last touched in the accent color. The Selection
tool poses: a press on a joint, on an instance the armature carries, or on a bone (which is pulled
by its tip) drags it, the bones following the pointer as it moves, and letting go keys the pose at
the playhead. A joint is pulled by inverse kinematics, the joints above it turning within their
limits; a root moves the whole armature. Between two poses the drag makes a pose of its own, which
the one before tweens into. With the Bone tool, Properties shows the joint last touched: its Turn,
Limit rotation with Min and Max, Remove bone (that bone and the ones below it go, the instances
stay where they are) and Release armature (plain instances again, where the pose put them). Each
change is one undo step.

## Icon strip

The narrow bar at the right edge is Animate's icon panel strip. It holds an icon for each panel
kept there, by default Layers, Color, Swatches, Align, Transform, Info, History, Motion Editor, Find and
Replace, Mannequin, Effects, Shaders, Rigs, Stop Motion and the Game panes. A click opens that panel beside the strip, 300 px wide (its left edge drags
it wider or narrower) and level with its icon, over the stage, so Properties stays in view while a color is picked; a second click on the icon, Escape, or
a press on the stage or another panel puts it away (a list or picker the panel opened does not).
Its title row has two buttons: dock it, which moves it into the stack on the right, in front, and
collapse it. A docked panel goes the other way from the collapse button at the right of its
stack's tabs, or Collapse to icon on its tab's right-click menu; it is added at the end of the
strip. Either way the panel is lit in the accent where it lands, its icon in the strip or its tab
in the stack, pulsing twice and fading out over 1.6 seconds, so the eye finds it among the others
(`workspace/arrival.rs`). The tool strip, the stage, the timeline and Output always stay docked, but the timeline
and Output can be hidden in their place, for someone who only draws: Window > Timeline
(Ctrl/Cmd+Alt+T) and Window > Output (F2) turn them off and on as Animate's do (a panel behind
another tab comes to the front first), and the hide button at the right of their stack's tabs, or
Hide on a tab's right-click menu, puts one away. With both hidden the stage takes their room
(`Layout::toggle_hidden`). Where each panel is (docked, hidden or in the strip, and the strip's
order) is saved with the layout and with each workspace (`flare_dock::Layout`), and Reset Layout
shows them again; a layout file that hides anything else, the stage or a stack, opens with it shown,
and a layout file that has a panel twice, the stage in the strip, or no stage, timeline, output or
tool strip is refused; a panel added to Flare after the file was saved is put at the end of its
strip. The
strip is not shown on Home.

The Layers panel is a compact stack for the active scene: click a row to choose its layer, double
click its name to rename it, and use the eye and lock controls to change visibility and editing.
Its toolbar adds layers and folders, reorders the active layer and deletes it; the context menu
offers the same layer operations as the timeline. These changes use the same validated commands
and undo history as the timeline controls.

The Brush options include built-in Plain, Pencil, Krita-style Ink, Blender Grease Pencil,
Calligraphy, OpenToonz-style Vector and Adobe Animate-style profiles, and four inking pens: G-pen
(width follows pressure evenly), Mapping pen (fine, widens only under a firm press), Turnip pen
(widens early) and Brush pen (a hairline under a light touch that comes in late and thins when the
hand is quick). The inking pens thin to nothing at no pressure, each has its own drawn pressure
curve, and all but the Brush pen taper both ends by 20 px. Five textured profiles follow: Dry
brush (a flat, angled nib dragging a few separate hairs that run out where the pressure lifts),
Bristle brush (loaded hairs that stay together), Charcoal, Chalk and Crayon (round sticks that
catch on the grain of the paper, chalk most of all). Nib shape, angle, flatness,
minimum pressure width and pressure response can be edited; New keeps the settings as a custom
profile in preferences.

The **Brush** list is a gallery (`workspace/panels/brush_gallery.rs`): every built-in and custom
brush is shown drawing the same pen stroke, a wave pressed lightly at the start, hardest in the
middle and lifting at the end, in three groups (Lines, Textured, Your brushes), so a brush is chosen
by the mark it makes. The brush in hand is drawn under the list and redraws as its nib, tapers and
texture are edited. Each swatch is the brush library's own outline of that stroke
(`flare_tools::brush::swatch`), drawn with the live preview's mesh, so it is exactly what the brush
paints.

**Bristles** (0 to 24) and **Grain** (0 to 1) are the texture of the brush in hand. Bristles
splits the stroke into that many strands side by side across its width, each in its own lane, so
they never overlap; 0 or 1 is one solid stroke. Grain breaks the strands up along their length,
most where the pen presses lightly and on the outer strands, as dry paint or charcoal does. The
breaks come from a noise seeded by where the stroke starts, so the same drag always makes the
same texture and the preview while dragging is what is kept. A textured stroke is still one vector
shape: each run of a strand is one closed piece of its outline (`BrushStroke::pieces`).

**Stabilization** (0 to 40, a Brush option) steadies the hand: each pen position, and its
pressure, is the average of the last that many positions, so wobble and pressure flicker are
smoothed away and the line trails the pen by about half that many samples. When the pen moves far
between two samples the window shortens (at full rate) and then grows back (at half rate), so a
quick, deliberate move lags less than a slow, careful one; the speed is judged on the screen, so
it is the same at every zoom. When the pen is let go the line catches up with where it was. The
G-pen steadies 6 samples, the Mapping pen 10, the Turnip pen 2 and the Brush pen 15; the other
profiles do not steady. **Taper start** and **Taper end** (0 to 500 px) thin the two ends of a
stroke: over that length of the line the pressure eases in from none, and out to none, along a
quarter sine, so the tip is as thin as the lightest touch. A stroke shorter than the two lengths
together tapers over all of itself. A mouse, which presses fully, gets tapered ends too. Both
settings belong to the brush in hand: choosing a profile or a custom brush sets them, editing them
edits the custom brush chosen, and they are kept with the preferences. What is drawn while dragging is
the stroke that will be kept: every frame the preview builds the committed outline itself, with the
Smoothing, the curve through the points, the nib's shape and the tapers, so nothing changes when
the pen is let go. The Pencil's preview likewise follows the smoothed curve it commits. Custom profile collections also have a bounded, versioned JSON format.
This does not read or write native `.kpp`, `.abr` or other application-specific preset
containers: those formats can contain engine-specific textures and settings that Flare's vector
brush model cannot preserve. A Blender-style sculpt/deformation tool is not implemented yet.

## Paint Brush

The Paint Brush is in the Pencil's slot of the tool strip, as Animate keeps it (`workspace/panels/tool_slots.rs`;
`workspace/gestures.rs` commits the drag). A drag lays a line in the stroke colour, not a filled outline: the
line is a stroke whose width follows the pen's pressure, and the Width tool reshapes it afterwards like any
stroke with a width profile. A mouse presses fully, so it draws a line of the set size.

Its tool options (`workspace/panels/paint_brush_options.rs`) are Size, Light touch (the width at the lightest
press, as a share of the size), and Taper start and end (the stroke narrows toward each end, in stage units).
The stabilizer and the Object Drawing switch are the shared ones. A live preview draws the centre line as wide as
the line will be. These settings are kept with the preferences. The Paint Brush has no modes and no tip shape:
it is a width profile over a centre line, as AniCraft's Paint Brush is (its ADR 0068). Art and pattern brushes,
are built: the Paint Brush's options choose Ink, Art or Pattern and the artwork (see
[decisions/ART-BRUSH.md](decisions/ART-BRUSH.md)).

The command line and the MCP server lay the same lines: `flare brush --paint-brush` and `brush_stroke` with
`paint_brush`, both one undo step (`flare_tools::paint_brush::lay_paint_strokes`).

## Tool strip

The tools are in two columns, in the order Animate's toolbar has them, divided by a line into
categories: Selection, Free Transform, Lasso; Pencil, Brush, Eraser, Rectangle, Line; Pen, Text,
Paint Bucket, Eyedropper, Asset Warp; Hand, Zoom and the "…" button. As in Animate a cell is a slot
that holds related tools and shows the one in use, with a small triangle in its corner: Selection
holds Subselection and the Magnet (see The Magnet below), Asset Warp is a cell of its own (see Asset Warp below), Gradient Transform has a cell of its own (see Gradient Transform below), Lasso holds Polygon (click the corners of a loop; a double click, Enter or a click on the first corner closes it and selects what it encloses) and Magic Wand (see Magic Wand above),
Rectangle holds Oval, Rectangle Primitive, Oval Primitive, PolyStar and Polygon (click each corner of an outline; a double click, Enter or a click on the first corner closes it into one shape in the fill and stroke in hand, and Escape drops it), Pen holds Add, Delete and

Rectangle Primitive and Oval Primitive are drawn by dragging a box, as the Rectangle and Oval are, but the shape keeps what it was drawn with. With the Select or Subselection tool, or a primitive's own tool, and one primitive selected, handles show on the stage: a square on each corner of a rectangle, which drags that corner's radius along its diagonal, and on an oval a circle at each end of its arc (dragged, the angle) and one on its hole (dragged, the inner radius). A drag shows the outline it would make and is one undo step on release. Properties lists the width and height, the corner radii or the angles, the hole in per cent and Close path for an oval; a number is applied when it is let go, so a scrub is one step. Break Apart makes a primitive an ordinary shape with the same outline, and an outline changed by hand (a moved point, Smooth, Bend, Warp) does the same: it is then no longer a primitive.
Convert Anchor Point, Pencil holds Paint Brush, Paint Bucket holds Ink Bottle, Asset Warp holds Bend Line (see Asset Warp and Bend Line below), and Hand holds Rotation and Time scrub. Press and hold a
slot, or right-click it, to open its list (it stays open when the button comes up, and letting go
over a tool picks it); picking a tool from the list makes it the one the cell
shows, and keys that pick a tool (A for Subselection, O for Oval) change what its cell shows too.
The "…" button (More tools) opens a list of the tools that are not in the strip:
Flare's own Mirror and Ruler, Smudge and Blur (see Blur and Smudge above), the Camera and the Bone tool, and 3D Rotation, 3D Translation, Deco and Bind, which are not built; Width is built (see Width below). Tools that are not built are dimmed with a note, like the menu's planned commands.
Escape, a pick or a click elsewhere closes a list. The strip scrolls
when it is taller than its panel.
Any tool in the dots list can be dragged out of it onto the strip, where it becomes a cell of its own just above the dots (the tools not built too, dimmed); a right click on it offers Remove from toolbar, and it is in the list again. The tools put there are kept with the preferences, and Restore defaults empties them. Escape, or letting go away from the strip, drops the tool being dragged.
Below them the fill and stroke colors are two overlapping squares, the stroke in front as a frame
around an empty middle (smaller in a strip one tool wide). Two small buttons sit side by side above
the squares, as in Animate's toolbar: black and white on the left and swap on the right. An outline shows only while the pointer is over a square. Click either square to choose it and open its color
picker, which starts with a No color button (an empty square is drawn white with a red slash): that
is how a shape is drawn with no stroke or no fill. The strip is one tool wide by default and runs
the whole height of the window, from the top bar to the bottom, with the timeline beside it, not
under it; it has two columns only when it is made at least 72 px wide. It is a shade lighter than
the page around it, with a thin dark line down its right edge. A layout saved with the old
arrangement opens as the new default.
The segmented control inside panels (Output's tabs, for one) marks the chosen segment by raising it,
with no underline.

The Properties panel follows what was done last, and has three tabs over it: Tool, Object and Frame.
A tool picked shows Tool, a selection on the stage Object, a click on a frame in the timeline or a
tween made Frame (where the tween is set: it is not in Object), and a click on empty stage the
document's settings (Doc, which has no tab). The layer's settings open from its menu in the timeline
(Layer Properties…). The tab it chose is raised; a click on another shows that one until the
selection or the tool changes, and Object is dimmed with nothing selected. A tool's amounts (brush
size, smoothing, stabilization, string length, tapers, angle, flatness, pressure response, light touch, stroke
width, corner radius, sides and depth) are Animate's slider rows: the name at the left and the value
at the right on one line, a slider the panel's width below it; the value is also a number field to
type or drag, and sizes slide on a logarithmic track so the small ones get most of it. Every row
fits the panel's width, however narrow and in any language: a control that does not fit goes on to
the next line and its words wrap, so no row runs past the edge and pushes the values after it out
of sight (a test draws every tool's options in a 240-point panel in English, German and French). The Tool tab shows only the paint a tool uses: the Paint Bucket its fill (and gradient) with Gap size, Animate's Don't close gaps, Close small gaps, Close medium gaps and Close large gaps (10, 24 and 48 screen points, so the same-looking gap closes at any zoom; small is the default); the Ink Bottle, the Line and the Pencil their stroke color, width, cap, join and style, with no Outline box, since they always lay down a stroke (the box, off, had dimmed the Line's width); a shape tool both, with Outline to leave its stroke off; the Eraser none, only its Size and Faucet. Something selected on the stage: a shape shows Position and size and its Fill and stroke
(fill color, outline on or off, stroke color, width, cap and join), which are changed on the shape,
a color when the picker is let go and a number when it is, each one undo step; a symbol instance
shows its symbol and type, Edit Symbol, Position and size, Looping for a Graphic, and Color Effect:
a Style list (None, Brightness, Tint, Alpha, Advanced, as Animate has them) and under it the values
of that style, a percent slider for Brightness, Tint and Alpha, the tint's color, or a multiplier and
an offset for each of Alpha, Red, Green and Blue. Picking a style keeps the look (Advanced starts at
what the other style did, the others at no change), a style is applied when picked and a value when
it is let go, each one undo step, and a line under it says a motion tween blends the effect into the
next keyframe's. Display and Filters are dimmed until they exist; several things show their shared Position and size.
Nothing selected but frames: the frame, with its tween and Ease. Nothing at all selected: the
settings of the tool in hand if it has any (the drawing tools), else the document (size, frame
rate, background, Publish Settings). Modify > Document asks for the document until the selection or
the tool changes.

## Dialogs

Every dialog is drawn with `flare_ui::dialog`: a card in the middle of the window over a dimmed
backdrop, with 24 points of room at the sides and 20 above and below (egui's own popup frame is a
menu's, too tight for a question), a bold title, labelled rows whose controls line up in one
column, and the buttons at the bottom right, at least 88 by 28, the one that does the thing filled
in the accent colour and rightmost. A choice that gives work up stands apart at the bottom left: the
question a close of unsaved work asks says what is lost ("Your changes will be lost if you don't
save them."), with Don't Save at the left and Cancel and Save at the right; Return saves, Escape
cancels.

**Insert > New Symbol** (Ctrl+F8), the Library's New Symbol button, **Modify > Convert to Symbol**
(F8) and the stage menu's Convert to Symbol ask first, in Animate's Create New Symbol / Convert to
Symbol dialog: Name (the first free "Symbol n", selected so typing replaces it), Type as three
cards with their icons (Movie Clip, Button, Graphic, in Animate's order), Folder (Library root,
dimmed until the library has folders) and, when converting, Registration, Animate's grid of nine
points: the symbol's own origin goes on that point of the artwork's box and the instance stands
there, so nothing moves on the stage. A name that is blank, too long or already in the library is
explained under the field and dims OK. OK or Return makes the symbol as one undo step; a new symbol
then opens for drawing in it, as in Animate, and a converted one stays selected on the stage. The
next dialog starts on the type and registration chosen last; a dialog given up keeps nothing.

## New Document

File > New (Cmd/Ctrl+N) and Home's New File open the New Document dialog, laid out as Animate's: the
kinds of project as tabs across the top, each an icon over its name (Character Animation, Social,
Game, Education, Ads, Web and Advanced), the chosen kind's sizes as cards on the left under
"Presets (n)", each drawn with its stage's proportions and its size and rate, and Details on the
right: Width, Height, Units (pixels, the only unit a stage has, so the list is dimmed), Frame rate
(up to 240) and Background color, then Create, which makes the project (in a tab of its own when the
open document has work in it), and Cancel. It is drawn as Flare's other dialogs are (Preferences,
Publish): in the middle of the window over a dimmed backdrop, with its title and an X at the top, and
the sizes are Home's own cards under Home's headings. Escape, the X and a click outside cancel too. Choosing a card fills
the details; editing them leaves the card. The sizes are the usual ones of each medium, Flare's own
list. The + by the tabs still makes a blank tab at once.

## Home

A plain launch opens on the Home page, laid out like Animate's: a sidebar with the app icon, name and
version, Home (and Learn, dimmed: not built), and the buttons New File, Open and Import; in the main
area **Create new** (cards for Character Animation 1920 x 1080 at 24 fps, Social 1080 x 1080 at 30,
Portrait 1080 x 1920 at 30, Web 1280 x 720 at 24, Classic 550 x 400 at 24, each drawn as a grey frame with the
proportions of its stage (the New Document dialog draws its presets the same way), and **Custom Size**, a plus card that opens the New Document dialog on
Advanced with a size of the person's own; it goes away if a tab is chosen over Home), then **Recent**: a list, as Animate's, of up to twelve projects
with a Filter box over the names and folders. The columns are Name (with its folder, dimmed), Date
modified, Size and Kind (Flare project, Animate document or Animate project). A click on a heading
orders the list by it, up, then down, then back to the order the projects were opened in; a file
whose size or time is not known yet goes last whichever way the column runs. There is no button on
Home to clear the list: it is **Clear recent projects** in Preferences, away from the filter and
the rows, because one slip there forgets every project. The time reads as how long ago ("2 hours
ago", then days, months and years), never a date, so it is the same in every time zone; a file that
is gone says "Not found". The files are read on a thread of their own, so a slow drive never
stalls the page, and a row says "Reading…" until the answer is in. The presets are Flare's own, not Animate's. Choosing a card, New File,
Open or Import leaves Home; a new project over an untouched document replaces it instead of adding a tab. On a phone (a touch window narrower than 600 points) the sidebar becomes a band across the top: the icon, name and version, with New File and Open side by side under them, and the projects run the window's full width.

The top bar's right end holds, from the left, Publish (an arrow up out of a tray, as Animate has a Publish button there), Play, Undo, Redo and the settings gear (Preferences), which is the rightmost button of the top bar, in the same corner on Home and in the editor. Preferences opens as a dialog in the middle of the window over a dimmed backdrop, like PaintCraft's. It has an X at the top right and Close at the bottom right, and Escape or a click outside closes it; Restore defaults, red, is at the bottom left. Its categories (General, Stage, Timeline and drawing, Recent projects) each have a bold heading with a picture, and the controls sit in a box inset below the dialog's own color, so a category reads as a block; they are not tabs.

Home is a view, not a document, and none of the document's controls show on it: the top bar has
no undo, redo, play or document name, there is no status bar, and the window is titled just
"Flare" (a document's title is its saved name, or Untitled, with `*` when unsaved). Keys and commands
that act on the document are off while it is up. The house and "Flare" at the left of the top bar
toggles it; choosing a tab, even the current one, goes to that tab's document. A
project named on the command line or recovered after a crash opens straight to its document.

A frame is never sent to the graphics card bigger than the card takes: one that would be is drawn cut short instead of closing the program (`flare-shell` `ui/card_budget.rs`), and the points the Subselection and anchor tools show on a shape are drawn as one light mesh, only those in view and at most 20,000 (a long brushed drawing has thousands; drawn one by one they once came to more than the card takes). A bug met while a frame is drawn (a panic) no longer closes the window with the work in it: the
window catches it, the tool in hand goes back to Selection with what it was in the middle of
dropped, the document is written to a recovery file at once, and the status bar says so
(`Workspace::recover_from_fault`). Every panic, caught or not, is written with where it happened
and the calls that led there to `crash.log` in the settings folder (beside the preferences), which
starts again past 512 KB. A bug met three frames in a row closes the program as before.

## Spacing

Docked panels (everything but the stage and the timeline, which use their whole area) keep their
content 10 px from the sides and 8 px from the top and bottom (`theme::PANEL_PADDING`); the gutter
between panels and around the dock is 3 px (`theme::GUTTER`). Between widgets: 6 by 4 px, with
8 by 3 px of padding inside buttons and 22 px rows. These are set in one place, `theme::apply`.

A panel taller than the space its stack leaves it scrolls. Panels with a list or a header that
should stay put (Properties, Library, Layers, History, Output, Swatches and others) keep their own
scroll area; the rest are given one where panels are hosted (`Workspace::pane_contents`). The
Motion Editor does not scroll: its graph takes whatever height is left.

All of these are the design size, which is compact, as Animate's panels are: 12 pt text (10.5 pt
small, 13 pt headings), rows 19 points high, 4 by 3 points between controls, 7 by 5 inside a
panel's edge, 2-point gutters, 3-point corners, 16-point tool icons, 14-point bar icons, a 20-point
tab bar, a 32-point top bar and a 30-point panel rail (`flare_ui::theme`, the workspace's
`panels.rs`, `dock.rs`, `types.rs` and `touch.rs`). The interface is drawn at the design size by
default. It was drawn at 115% before the interface was made compact, so a preferences file from
before (no `interface_defaults`) that still holds 115% was never set by hand and is read as 100%;
a size chosen by hand is kept. A tool cell whose tools are all still to come would be left out of
the tool strip, where it would only show as a dim button. Preferences > General > Interface size
offers 50%, 60%, 70%, 75%, 80%, 90%, 100%, 115%, 125%, 150%, 175% and 200%, kept with the
preferences (`interface_size`, a factor brought into 0.5 to 2 when read). It is applied as egui's zoom (`flare_ui::scale`), so every
panel, row, icon and text grows together and nothing is sized twice. A size above 100% is lowered
as far as it has to be for the window to keep the workspace's smallest layout
(`MIN_WINDOW_SIZE`, 960 by 600 points), but never below 100% for that reason, so a small window
is not cut off. On macOS the integrated top bar keeps the title bar's height on the screen
(28 points, at least 24 at the interface's size) and the window buttons' width, which the system
draws at a fixed size. The stage's zoom is separate and unchanged by this.

## Eraser

The **Eraser** (E) rubs out what it is dragged over as it goes: fills lose the area it covered and
lines lose the stretches it crossed, at the current frame, while the pointer moves, and the whole
drag is one undo step. It keeps to the layer chosen in the timeline (by clicking the layer or one
of its frames, or by drawing on it; a chosen folder takes in the layers inside it), so what is
drawn on the other layers is safe; with no layer chosen it reaches every shown, unlocked layer. It changes that frame and no other: on a frame
a keyframe holds from before, the frame becomes a keyframe of its own first, so the keyframe and its
other frames keep their drawing (on a keyframe's own first frame, the keyframe is what changes). Escape (or anything else that cancels the drag)
puts back what it rubbed out. A click rubs out a dot. **Size** (1 to 400 px) is how wide it rubs;
a round outline of that size follows the pointer. A straightened drag (Straight, or Shift held when
it starts) shows the area it will rub out see-through and rubs it out on release. Pen pressure
does not change it. With **Faucet** on, a click deletes the whole shape under it instead, from that
frame alone and on the chosen layer in the same way (looking past shapes on other layers drawn
over it), which is what the Eraser did before it could rub. With the Eraser in
hand, Properties shows the Tool tab with its Size and Faucet, and rubbing out does not move it to
another tab. Symmetry and Straight (Shift) apply as they do to the
Brush, and so do the Stabilizer and the Ruler below. Symbols, bitmaps and text are left whole.

The Pencil, the Brush and the rubbing Eraser share how the hand is steadied and guided, set in
their Tool tab. **Stabilizer** is Off, Moving average (the line trails the pen by an average of its
last positions and runs on to it when the pen lifts), Average + catch up (the same, but a pen that
slows down or stops is reached in a moment, so corners stay sharp) or Pulled string (the line
follows the pen on a string, drawn on the stage as a line and a ring at the pen, so a wobble
shorter than the string never reaches it, and the stroke ends where the line is). The averages
take **Stabilization** (the Brush's is kept with each brush; the Pencil and the Eraser share one),
the string its length in screen pixels. **Ruler** is None, Parallel lines (at an angle),
Perspective (one to three vanishing points; each stroke takes the point it first heads for) or
Ellipses (concentric about a centre, turned by an angle, as round as Roundness). Before a stroke,
the track the ruler would give through the pointer is drawn faintly, and its points as orange
rings; **Place on stage** turns drags on the stage into moving those points until it is clicked
again. The ruler's points start placed on the stage the first time a ruler is chosen and are not
kept between sessions; the stabilizer is.

Like the Brush, the Eraser is several erasers, picked from the **Eraser** list at the top of its
options in Properties, each with its picture and, when pointed at, what it does. The first is the
Eraser above, which rubs out; the rest are the **vector erasers**, after OpenToonz's, which take
lines by the piece or whole rather than rubbing out an area. Whichever is picked stays picked
while other tools are used, and E, the pen's button and the toolbar give the Eraser back as it was
left. They keep to the same layer and frame as the Eraser, each drag is one undo step, and Escape
puts back what a drag took. Symbols, bitmaps and text are left.

- **Vector: Segment** (the first of them) takes, from each line its round tip touches, the stretch
  out to where other lines cross it on either side, so where lines meet only the piece rubbed
  goes; a line nothing crosses goes whole, and one that loops over itself is split there too. A
  line drawn with a stroke (the Pencil with a mouse, the Line, the Pen, a shape's outline) is split
  along its middle where it meets the far edge of the line crossing it, so what is left ends flush
  with that line; a shape's fill stays under what is left of its outline. A fill no wider than a
  line, 64 units (a Brush stroke, a Pencil line drawn with a pen), is sliced along the edges of what
  crosses it and loses the parts the tip touched. Only lines cross: a fill wider than that is an
  area (what the Paint Bucket pours under line art, laid up to the lines' edges), which Segment
  leaves alone and which crosses nothing, as it would otherwise slice the lines along their
  length. What crosses a line is what is drawn with it on the same layer at that frame. It works as
  the drag goes, sharing the Eraser's Size and Pressure sets size, and a click takes the stretch
  under it.
- **Vector: Whole Line** takes every shape the tip touches, whole, as the drag goes; a click takes
  the one under it.
- **Vector: Rectangle** drags a box from where the press began and **Vector: Freehand** draws a
  loop, each outlined on the stage; on release each takes every shape that lies wholly inside, so a
  shape the box or loop only crosses stays. A click takes nothing, and Faucet belongs to the Eraser
  that rubs out.

Whether a shape is touched or inside is judged by the same cut the Eraser rubs out with. On a
raster layer a vector eraser finds no lines and rubs out no pixels; the Eraser that rubs out does
that. OpenToonz's Polyline type, its Lines and Areas modes and its frame range are not built.

## Ruler and Mirror

Everything drawn goes into the **active layer**, as in Animate: a new shape (Rectangle, Oval, Line, PolyStar, Polygon, Pencil, Brush, Pen, Text) joins the keyframe of that layer at the playhead as one more element, drawn above the others; on a frame with no keyframe a new one starts there and lasts up to the layer's own next keyframe, or one frame when there is none (layers are independent: a drawing on frame 1 of a new layer beside a long one is one frame, not the other layer's length), and the layer's keyframe before it is held up to it, so the empty frames between show that drawing rather than nothing; a document with no layers gets "Layer 1" first. Starting to draw (Pencil, Brush, Rectangle, Oval, Line, PolyStar) lets go of the selection, so its box is not left over the new stroke. Locked, hidden, folder, mask, guide and camera layers, and a keyframe that tweens or holds a camera, refuse a drawing and say why in the status line. A click picks one element (a stroke is picked within a few units of its path, so a hairline pencil or line is not missed; a click that lands on nothing picks the line or shape edge nearest the pointer within 8 screen pixels at any zoom, so a rough sketch's thin lines can be picked without hitting one exactly), Select All and the lasso pick every element (the lasso takes a stroke when any part of its path is inside the loop), and Move, Delete, Duplicate, Group, Convert to Symbol and the Align panel act on the elements picked (Convert to Symbol puts every element picked into the one new symbol, on one layer in the order they were stacked, as Animate does). Modify > Arrange (Bring to Front, Bring Forward, Send Backward, Send to Back) and the Align panel's Bring to Front and Send to Back move an element up or down among the others of its keyframe, and a keyframe that holds only that element takes its layer to the top or bottom of the layers, as before. Every tool that draws shapes (Rectangle, Oval, Line, PolyStar, Polygon, Pencil, Brush, Pen) shows **Object Drawing (J)** in its options, and J switches it while one of them is in hand (Shift+J in the OpenToonz and Tahoma2D shortcut sets, where J is the Pencil); it is kept with the preferences. Ticked, each shape drawn is a drawing object of its own. Unticked is **Merge Drawing**: a shape's fill and its line become two elements, picked and moved apart; its fill cuts away the merged fills and lines underneath that it covers, and joins a merged fill of exactly the same solid colour that it overlaps into one fill; a new line splits strokes at intersections and separates a fill when it crosses it completely; and the merged drawing sits beneath the drawing objects, symbols and bitmaps of the keyframe, which it never changes, as in Animate. Text is always a drawing object. The Paint Bucket's fill, poured in Merge Drawing, is merged drawing too, and joins every merged fill of exactly its solid colour it touches into one, without cutting the lines around it (`flare_tools::drawing::join_poured`): a shape painted inside in its own colour is one drawing; poured over a drawing object it stays a drawing object. The Selection tool reshapes merged drawing that is not selected, as Animate's does: a press along a line or an outline bends it through the pointer with its ends fixed, and a press near the end of a line or a corner (a point where the outline turns by more than 20 degrees) moves that point, with every merged line in the same keyframe that meets it there (within 0.05 units), so lines drawn end to end, a stick figure's body and limbs, stay joined while they are posed. A point a line runs smoothly through bends rather than moves. The pointer shows which a press will do (see the pointer above), the stage shows the change while the button is held, and the release is one undo step. A press that moves less than 4 screen points is a click, even when the window system calls it a drag (a trackpad tap, a pen, a press held a moment), and picks the line, so its width and colors can be changed in Properties. The Line tool starts and ends a line on a point of the merged drawing on the active layer when the pointer is within 16 screen points of one, as Animate's Snap to Objects joins lines, so that the ends drawn there are one joint; a ring on the stage marks the point it will join, before the press and while dragging (`flare_tools::reshape`). As in Animate, Object Drawing starts unticked (a preferences file saved by an older version starts in Merge Drawing once). A marquee or a lasso across merged drawing cuts it along its edge, as one undo step, and selects the part inside, to move, recolor or smooth on its own; what the cut leaves is made of short straight pieces (as what the Eraser leaves is), which **Modify > Shape > Smooth** turns into soft curves, a little more each time, on any shape selected; the Selection and Lasso tools' options have it as a Smooth button too. Selected merged drawing is covered with fine white dots where it has ink, as in Animate, while a drawing object, a group, a symbol or a picture has a blue box (`workspace/selection_look.rs`). Break Apart turns a drawing object into merged drawing, and a group or a symbol broken apart gives its drawings back merged (`flare_tools::grouping::merge_drawing_object`). Delete on every drawing of a keyframe leaves the keyframe, empty.

Double-click a merged stroke to follow its connected strokes in the
same keyframe. Double-click a fill to include the strokes on its border and inside it. The Line
tool looks for an edge in reach when it finds no anchor. Matching straight solid strokes can
become one at a shared endpoint when no other stroke joins them there.

With Subselection, dragging a point or one of its curve handles shows the result on the stage
until it is let go, as one edit. Arrow keys move the selected point one screen pixel,
or ten with Shift. A merged endpoint snaps when it approaches another stroke on the same
layer and lands within half a screen pixel. A press away detaches it.

A brush stroke with only two pen samples can still reach its full pressure between tapered
tips. Speed-sensitive brushes taper the speed contribution as well.

The **Ruler** tool (M) measures: drag between two points and the stage shows the distance, the
angle (counter-clockwise from the right, up positive) and the offsets. The reading stays until the
next drag and is repeated in the tool's options.

The **Mirror** tool (X) holds the symmetry settings. Symmetry is Off, Left-right, Top-bottom or
Four-way; click the stage, or type x and y, to put the axes (the middle of the stage until set).
While Pencil, Brush or Mirror is in hand the axes are drawn in pink. With symmetry on, each
Pencil or Brush stroke is drawn with its reflections, all in the same keyframe of the active layer, as one undo step.
The same tool offers Copy left-right and Copy top-bottom (also Modify > Transform > Mirror Copy), which put a
reflected copy of the selection across the axes, and Flip.

The **Line** tool (N) draws a straight line from where the drag began to where it ended, in any
direction. While Shift is held the line keeps to the nearest of eight directions, 45 degrees apart
(level, upright and the diagonals), and its end is the point of that direction closest to the
pointer; Shift can be pressed or let go during the drag, and the preview shows what will be drawn.

The **Rectangle** and **Oval** tools keep equal sides while Shift is held, so they draw a square or
a circle: both sides take the longer of the two the drag has gone, from the corner where it began
toward the pointer (`flare_tools::square`). As with the Line, Shift can be pressed or let go during
the drag, and the preview shows the square or circle that will be drawn. PolyStar's sides are
always equal.

Pencil and Brush also have **Straight**: with it on, or while Shift is held, a stroke is the
straight line between where the drag began and where it ended.

**Pencil modes.** The Pencil has three modes, as in Animate, chosen in its tool options and kept with
the preferences: Straighten turns a rough drag into straight pieces, Smooth into curves (the default,
as the Pencil always was) and Ink keeps the line almost as drawn
(`flare_tools::stroke_mode::PencilMode`). The **stroke style** a line will come out in (Straight for
the Line tool, the Pencil's Straighten, or any Pencil or Brush stroke while Shift or Straight is on;
Smooth; Ink; Brush) is shown as a small badge of an original white icon (`stroke-straight`,
`stroke-smooth`, `stroke-ink`, `stroke-brush`) beside the pointer on the stage, in the tool options
and in the status bar, and it changes at once when the mode or Shift changes. Object Drawing (J, or
its checkbox in the options) is shown on the Rectangle, Oval, Line, PolyStar, Polygon, Pencil, Brush
and Pen, and each of them honours it: every shape they draw goes through the same placing step.

**Insert > Stick Figure** puts a head, body, two arms and two legs on six new layers named for their
parts, each a drawing object (a merged shape when Object Drawing is off) in the stroke color and
width in hand, across the middle of the stage, as one undo step. Arms and legs are drawn with a bend
at the elbow and knee, so each limb is a layer ready to turn about its shoulder or hip
(`flare_tools::stick_figure`).

**Insert > Stick Figure with Rig** makes the same figure poseable: a symbol for each limb (ten: head,
body, and an upper and lower arm and leg on each side, each drawn about the joint it turns on), one
symbol holding an instance of each at its joint, and a rig for that symbol with a bone for each limb
and angle limits at the neck, back, shoulders, elbows (which fold one way), hips and knees. The scene
gets one layer with the figure, the Rigs panel opens on its rig, and bones can be posed and keyed
there, as one undo step. The bones carry the instance each one moves; the stage shows the pose as
bones, since drawing instances through a rig's pose is not built (see SURFACES.md).

**Pen pressure** sets how wide a Brush stroke is, and how wide a Pencil line is. The Pencil's
**Pressure** option (on by default) has its own **Light touch** (0.1 by default, finer than the
Brush's); under a pen its line thins where the pen presses lightly and is kept as the filled
outline the Brush makes, round and in the stroke color, because a stroke of one width cannot hold
a different width at each point (`flare_tools::pencil::PencilPressure`). A mouse line, a pen line
pressed fully all the way, a dashed or other drawn style, and any line with Pressure off stay the
plain stroked path, whose width, cap and style can still be changed later. For the Brush, Size is the width at full pressure, and **Light
touch** (0 to 1, 0.15 by default, a tool option) is the fraction of it a stroke thins to at the
lightest touch; in between the width follows the pressure in a straight line. A mouse, a finger,
or a device that reports no pressure draws at full pressure. Pressure reaches the Brush from a pen
in the browser build (the page's pointer events on the canvas), from the window system on
Windows, from the X server on Linux when a pen is plugged in when Flare starts, and from AppKit's
events on macOS (`FLARE_TABLET=off` turns the last two off; started from a terminal, Flare says
`pen pressure from:` there once it has seen a pen, so a tablet whose driver does not mark its
events as a pen's can be told from one that does; on macOS `FLARE_TABLET=log` writes every
pointer event there, and a plain mouse event within a quarter of a second of the pen's own is
taken as the pen's motion, for drivers that send pressure and motion apart). Native Wayland does not pass pressure
yet. A Brush
stroke is saved as the outline it painted; its centre line is simplified only where neither the
line nor its width changes by more than the Smoothing allows, and no point loses more than a
quarter of its own width, so a press or a taper along a straight stroke is kept (a thin tapered
pen kept only its pointed ends before, which left no line for the Paint Bucket to fill inside), so the width a pen gave is kept in the drawing and
playback and export draw the same width; the pressure itself is not kept, so it cannot be changed
after the stroke is made. Pencil draws a line of one width and ignores pressure. Light touch is
not kept in Preferences, so each session starts at 0.15.

## Gradients and picture fills

The Tool tab's Fill controls (for the drawing tools) have a Gradient checkbox. When it is on, the
gradient is set out in one column: the fill color is the start, the To color the end, and between
them Colour stops (a row for each stop with its position from 0 to 1, its color and a remove
button, and Add stop, which stops at 15 stops in all). Type is Linear or Radial (a radial gradient
runs from the middle of what is drawn out to its side; Vertical is for a linear one), Spread is Pad,
Reflect or Repeat, and a strip shows the whole ramp. A shape drawn with the gradient on gets it.

The selected shape's Fill section has the same gradient controls under a Gradient checkbox, with
Apply gradient, which gives the shape the gradient across its own outline (one undo step). Picture
chooses a picture in the Library, Tiled repeats it across the shape and Smooth samples it smoothly
when it is scaled; Apply picture puts it on the shape at the shape's top-left corner. A picture
that is not in the Library cannot be chosen, and Apply picture is dimmed until one is.

The controls wrap on a narrow screen like the other rows. Gaps: a gradient runs horizontally or
vertically only (no angle), the drawing tools do not paint with a picture, and the eyedropper takes
a picture's flat color. The command line and MCP server do the same things (`flare fill`,
`set_fill_gradient`, `set_fill_bitmap`); see [SURFACES.md](SURFACES.md).

## Swatches

The Swatches panel (Window > Swatches, in the icon strip by default) is Animate's: a row of
twelve greys from black to white, the 216 web-safe colors in the classic twelve columns (the red
steps in pairs side by side, green down the rows, blue across; `flare_core::swatches`), Skin
tones (twelve from the fairest to the deepest, and under each its shadow, darker and warmer, so a
character's skin and its shade are picked side by side; `flare_core::swatches::skin_tones`), and
Your swatches. A click on a cell makes it the color the Color panel is setting (fill, stroke or the
gradient's end), and pointing at one shows its hex value. The + keeps the color being set as one
of the person's own (each color once, at most 120; a full list says so), and a right click on one
of them deletes it. They are kept with the preferences, not in the document. The web-safe colors
are the web's standard palette, not Animate's artwork; the skin tones are Flare's own.

## Shaders

The Shaders panel (Window > Shaders, in the icon strip by default) lists the project's named shader
graphs, each with a 48 px picture of what it draws, drawn again only when its graph changes. Import...
reads a graph file (JSON, at most 1 MiB), Export... writes the chosen one, Remove takes it out;
each is one undo step and goes through `flare_editor::shader_library`. There is no node editor yet.

## Rigs

The Rigs panel (Window > Rigs, in the icon strip by default) lists the project's library symbols
and marks those with a rig. Choosing one (or choosing it in the Library) shows its bones (index,
name, parent, length) and its keyed poses, with Add bone (name, parent, length, rest angle), Set
pose (frame, bone, angle), Remove on a pose and Remove rig; a symbol without one offers Add rig.
Each is one undo step and goes through `flare_editor::rig_library`, which refuses a bad parent, a
missing bone or a second rig for a symbol and says why. Angle limits, IK goals and the instance a
bone moves are set from the command line and the MCP server.

## Stop Motion

The Stop Motion panel (Window > Stop Motion, in the icon strip by default) is the project's capture
session. With none, it offers the rate and hold to start one; with one it shows the frame count and
length, the rate, each frame's hold (drag to change it) and Remove, Add pictures... (PNG files, read
off the UI thread), Lay on timeline (a new layer of keyframes, each held for its hold) and End
session. No camera backend is built, so frames come from picture files. Each edit is one undo step
and goes through `flare_editor::stop_motion_library`.

## Game

The game is a small game-engine editor over the project's game description, in the layout of
Unity, GDevelop and Scratch, and each of its parts is a pane of its own, so a workspace arranges
them as it arranges the drawing panels. Every edit goes through `flare_tools::game`, so each is one
undo step and the library refuses what is not valid. Window > Game holds the five panes: **Game**,
**Hierarchy**, **Game Assets**, **Inspector** and **Events**, each also in the icon strip.

- **Game** (the scene view pane): Play, Pause and Stop sit over it. Play runs the description live
  (`LiveRun`, the same world `flare game run` steps) at the document's rate with the arrow keys,
  Space and Enter as the keys held; the scene shows the entities where the run has moved them, and
  Stop puts them back. A run never changes the project.
- **Scene view**: every entity with a transform as a box (a body, a trigger zone, a camera's view, a
  UI element, a marker), with its library picture drawn in the box. Drag a box to move it (one undo
  step on release); the chosen box has an X (red) and a Y (green) arrow that hold the move to one
  axis. Drag the background to pan, scroll to zoom.
- **Hierarchy**: the entities, with a name field, a template (Empty, Player, Platform, Ball, Coin,
  Zone, Camera: each one batch of components) and Add. A game is flat, so it is a list, not a tree.
- **Game Assets**: the library's symbols with a picture each; a click gives the picture to the chosen
  entity, or makes a new entity drawing it when none is chosen.
- **Inspector**: the world's gravity (X, Y and the None, Earth and Moon presets) and the chosen
  entity's components as typed fields (numbers, switches, choices, text) with Remove, and Add
  component. A drag or typing is one undo step when it ends; a value the library refuses is said
  and changes nothing.
- **Events**: the event sheet, the game's reactions read from its components as "When this: do that"
  rows (a zone entered, an action pressed, a key held, the game started), a form that adds a block
  to the chosen entity (adding the zone it waits for in the same step), and the scripted run with
  its digest.

The **Game** workspace (Window > Workspaces > Game) puts Hierarchy and Game Assets in a column on the
left, the Game pane, the Inspector with Properties and Transform, and Events in a column on the
right, with the stage and timeline between them. A phone shows each pane as a sheet from the strip.
The export is in `flare game export` and the MCP server.

## Tour

Help > Learn lists short lessons, and Take the tour (the Home welcome) and each lesson's Try it
start an interactive tour over the real workspace, as the tutorials of Godot and game engines
do: the interface is dimmed, the widget the step is about is lit with a ring, and a callout
says what it is for, with Back, Next and Skip (Escape skips too). The dimming is only paint, so the
lit widget works, and a step that waits for an action (picking the Pencil, opening Window > Rigs,
Publish) finishes when the person does it; Next always works, so a step is never a trap.

The steps are `flare_tour`'s: a target id (`tool.pencil`, `menu.file`, `panel.timeline`,
`bar.publish`), the message key of the words (in every language) and what finishes the step. The
workspace registers where each of those widgets was drawn this frame (only while a tour runs), so
a step whose widget is not on screen (a panel shut or tabbed behind another, a menu folded into
the "»" menu on a phone) first opens the panel it names and otherwise shows its callout in the
middle with no hole in the dimming. On a window under 600 points the callout is a sheet along the
bottom. `flare tour` and the MCP `list_tours` print the tours as data in any language of the
interface.

## Effects

The Effects panel (Window > Effects, in the icon strip by default) is OpenToonz's and Tahoma2D's
FX schematic for the active layer of the scene: the layer's picture flows from its Layer node
through effect nodes into its Output node, and the Output is drawn in the layer's place, on the
stage and in every raster export. Its title names the layer. Add Effect lists Drop Shadow, Glow,
Blur, Adjust Color, Tint, Opacity, Snow and Over; the new node joins the end of the chain, so it
shows at once, and is chosen. Remove takes the chosen node out and joins the chain again; Clear
All takes every effect away. Each is one undo step.

The graph view below them draws each node as a box, its inputs as dots down the left with their
names and its output as a dot on the right, and the wires as curves; what reaches the Output is
drawn in the accent color, the rest dimmed. Drag from an output to an input to connect them (a
connection that would make a loop is refused with a message), click a connected input to cut it,
drag a box to move it (the picture does not change), drag empty space to look around, and Delete
removes the chosen node. A drag counts from where it was pressed, so a box follows the pointer
exactly.

Under the view are the chosen node's settings, each a slider with a number to type (a color has
the color picker): lengths in px, measured on the stage, angles in degrees, amounts in percent.
While a slider is dragged or a number typed, the stage shows the change at once without making an
undo step; letting go applies it as one. A mask, guide, camera or folder layer draws nothing for
effects to change, and inside a symbol effects are not offered: the panel says so in place of
the graph.

## Mannequin

The Mannequin panel (Window > Mannequin, in the icon strip by default) is a 3D figure to pose and
draw from, as Clip Studio's 3D drawing figures are: a smooth male or female body, pale grey and
lit from the upper left, with guide lines round and along it (the lines down the middle of the
front and back in orange), an outline, and its shadow on a floor grid. Posing works as it does
with such a figure. A drag on any part pulls it and the body follows: a hand, forearm, foot or
shin brings the arm or leg with it, an upper arm, thigh, the head or the chest swings about its
joint, and the hips move the whole body. Pinned hands and feet stay where they are (both feet
start pinned, so the hips dragged down crouch over them). A right click on a hand or foot, or the
Pinned toggles under the view, pins or frees it. A click picks a part, tints it, and shows three
rings round its joint (bend red, twist green, side blue, the half toward the viewer bold); a drag
along a ring turns the joint about that axis alone. With Alt a drag turns a part about the line of
sight. A drag anywhere else turns the view round what it looks at, a right or middle drag (or
Shift) slides it across, and scrolling or pinching zooms toward the pointer (Shift-scrolling
slides); none of it scrolls the panel. A double click on a part makes the view look at that part
and turn round it; on nothing, it frames the whole figure, wherever it was moved to. In the view's
top right corner: Zoom out, Zoom in, Frame the figure, and a menu of the sides to see it square
from (Front, Back, Left, Right, Top, Bottom). The view has no keys of its own: the arrow and letter
keys stay the stage's. Every joint stops where a body does: a knee bends one way, a
neck turns so far. Above the view: Reset view, guide lines on or off, pin both feet, and at the
right the expand button, which makes the panel wide and the view tall (again to put it back). A
grip under the view drags it taller or shorter (a double click puts it back). Under the view, Pose
from a Picture: Import Picture brings in a picture of a person (any picture kind Flare imports),
and the figure takes their pose by itself: the person is found in the picture (a pose detector
built into Flare, which works offline; a spinner shows while the picture is read and looked in),
and the figure turns to face the picture, which stands behind it, see-through, the figure over
the person, and turns with it. The joints found show as fourteen marks, a stick figure (the
person's left side blue, their right orange). A mark that is wrong is dragged onto the person's
head, neck, shoulder, elbow, hand, hip, knee or foot, and a right click on one steps it through
auto, nearer (+) and farther (−) than the part it hangs from, for what a flat picture cannot tell;
Copy Pose then poses the figure again. With no one found, the panel says so and the marks start on
the figure's joints, to drag onto the person by hand. Copy Pose poses the figure from the marks,
turns it to the front and moves the picture so the figure stands over the person; with too few
marks (both hips and the neck at least) it says so and changes nothing. Marks on the Figure puts
the marks back where the figure's joints are, Show the marks hides them, Opacity, Remove Picture
and Import Picture again for another. The picture is only looked at: it is not in the document,
the preferences or an export. Then: the
body, the built-in poses (Stand, T-Pose, A-Pose, Walk, Run, Sit, Crouch, Kneel, Jump, Reach Up,
Wave), Mirror and Reset; Pinned; Bend, Twist and Side sliders for the picked joint (and Raise for
the whole body); Proportions (head, shoulders, hips, arms, legs, torso and build); and View (turn,
tilt, perspective, zoom, and Front, Side and Back).

The model row under the body chooses what the posed figure wears: the built-in body, or a model of
your own (a glTF, a GLB with embedded buffers, or an OBJ, up to 8 MiB, 100 000 vertices and
triangles; Import model... in the panel or View > Mannequin > Import Model...). The model is fitted to
the figure's height, stood on the floor, and each point of it follows the nearest bone, giving way
smoothly to the joint at the end of that bone, so the skeleton, its limits, the rings and the poses
all work as before; guide lines are not drawn on it. It is kept in the project (up to eight, schema
9, one undo step to add or remove each; View > Mannequin > Next Model cycles them), and Place and
the stage copy use it. Textures and materials are not read, only triangles.

On the Stage shows the figure over the stage, see-through, at a place and height of its own (the
middle of the stage, four fifths of its height, to start); it is only drawn on the screen and is
never in the document or an export. Place on a Layer puts it, shaded as the view shows it, as a
picture where Place Into says, as one undo step: New layer, a layer named Mannequin at the top of
the scene from the playhead to the end, drawn at half opacity while editing; This keyframe, the
active layer's keyframe at the playhead beside what it holds, so several figures share the same
frames; or New keyframe here, a keyframe of its own on the active layer from the playhead (the one
shown there is cut short), so each stretch of frames of one layer can hold another pose; or Under
the drawing, a guide to draw over: a locked layer at the bottom of the layers, below every
drawing layer, that shows on the stage (half see-through; its Opacity is the layer's, and hiding
the layer switches it off) and is in no export, publish or saved Animate file. It keeps the layer
you draw on and the tool in hand as they are. Where the
layer shows nothing at the playhead either of the last two starts a keyframe up to the layer's
next one; a locked or hidden layer, a folder, mask, guide or camera layer is refused with the
reason. The same pose placed again shows the picture the library already has. The placed figure
is selected with Free Transform: drag it to move it and its handles to scale, turn or skew it, as
any picture (the Selection tool picks it again anywhere in its rectangle; lock the layer to draw
over it without picking it). It is artwork like any other, so it is hidden or deleted before
export. The figure is kept with the preferences, not in the document.

## Drawings that stay, and the frame picker

A drawing stays on show in the frames after it, until something new is drawn or a blank keyframe
(Insert Blank Keyframe) ends it: a layer made in Flare *holds* its last keyframe past its end (a
layer imported from Animate keeps the ending it has; `flare layer hold` and the MCP's
`set_layer_hold` change it). Drawing on a frame that only shows what an earlier keyframe holds
starts a keyframe there with a copy of what was held and the new strokes beside it, so the frames
before are as they were and the held drawing stays; it is one undo step. A tween cannot share its
keyframe, so drawing inside one is refused as before. A paste or a placed picture still joins the
keyframe that shows at the frame.

The frame count in the status bar opens the frame picker: a frame number field (from 1), Previous
and Next Keyframe, and a grid of the scene's frames (a keyframe is lighter, the playhead is the
accent colour; a click goes there). `flare frames` and `flare goto`, and the MCP server's
`list_frames` and `goto_frame`, ask the same library (`flare_editor::frame_picker`); the MCP
server remembers the frame it went to, and `draw_rect` draws there when it is given no start.

## Import Video

File > Import > Import to Stage and Import to Library bring a Flash movie (or a `.fla`) into the
open document instead of opening it on its own. The file is read on a worker; its library comes
along (a symbol whose name is taken here is renamed, `Ball 2`; a picture the document already has
is shared), and its main timeline becomes a Graphic symbol named after the file. Import to Stage
also puts that symbol on a new layer at the top, from the playhead, so the movie plays frame for
frame with the scene and sits where it was on its own stage; Import to Library only adds it. It is
one undo step, and what was left out (other scenes, the camera, a different frame rate, sounds not
placed) goes to the Output panel (`flare_editor::import_into`). Both are dimmed inside a symbol.

File > Import > Import Video brings a movie in to draw over, as Animate's embedded video plays
along the timeline. After the file is picked, ffprobe is asked what it is (on the video worker,
so the window never waits) and the Import Video dialog opens with the file's name, size, rate and
length, and the choices: Frame rate, how many pictures are taken from each second of the video,
each one frame of the timeline (the document's rate to start, which keeps the video's timing; a
button sets the document's and one the video's own); Import at most, the most of the video read
from its start, in minutes (as much of the first minute as fits, to start); Longest side, the size
each picture is kept at (960 pixels to start, never enlarged; the video is fitted to the stage
whatever it is); and Opacity, how see-through the layer is while editing (fully opaque, to
start, as a video editor shows footage; lower it to trace over the video). Under
them the dialog says, as each choice changes, what it makes: how many frames and how much of the
video, how long the frames last at the document's rate and whether that keeps the video's timing
(12 pictures a second in a 24 fps document play at 200% of its speed, and it says which rate
would keep it), and the megabytes the pictures take of the room the document has. Pictures are
kept decoded, so a document holds 1 GiB of them and 4096 at most: a video that does not fit says
so in red with a button for the longest length that fits and one for the largest size, and Import
stays dimmed; above 256 MB it says in amber that the project will be slow to save and open. Add
to the Library only, under the choices, keeps the video in the Library to be dragged onto the
timeline later (the Opacity is then dimmed: a video placed from the Library is shown whole).
The note under it says where the video goes, that its sound comes too, and that it is exported
with the animation.

Import (or Enter) reads the pictures on the video worker while a progress window counts them;
Cancel or Escape stops the reading and changes nothing. The pictures become one Graphic symbol
named after the file, a picture to a frame (a picture that repeats, as in a still shot, is kept
once and held), and an instance of it plays once on a new layer at the bottom of the scene from
the playhead, for as many frames as there are pictures, drawn see-through. It is one undo step.
The instance is selected with Free Transform, so the video is lined up straight away: moving,
scaling or turning it moves every picture, since they are one symbol. The Selection tool picks it
again anywhere in its pictures' rectangle; lock the layer to draw over it without picking it. In
the browser the menu item is dimmed: reading a movie needs ffmpeg, which a page does not have.

## Library folders

A symbol's name is its path in the library, folders and its own name joined by `/`, as in an
Animate document, so a library brought from one keeps its folders (`flare_tools::library::folders`).
The list is a tree (`panels/library_tree.rs`): in each folder its folders first, by name, then its
symbols; a click on a folder opens or shuts it and chooses it, so the bar's Rename and Delete act on
it, and a double click names it again. New Folder, under the list, makes "Untitled Folder"
where the library was last clicked, ready to be named (Enter or a click elsewhere keeps the name,
Escape the old one); a symbol dragged onto a folder, or onto a
symbol inside one, goes in it; a symbol's menu has Move out of the folder, and a folder's menu has
New folder, Rename folder and Delete folder, which moves what it held up a level. Each is one undo
step, refused with the reason when two symbols would end up with one name. Renaming a symbol types
its own name only. While the search box holds text the list is flat, each symbol by its whole path.
A folder with nothing in it lives only until the document is closed. XFL and `.fla` export list
the folders (`DOMFolderItem`) for Animate.

## The Library's Media section

To update artwork shared by several placements, import its revision into the Library, select
the old image, then choose **Replace image with…** and the revision. The menu appears when
another still image has the same dimensions. All placements keep their transforms and the
original Library name. Undo restores the previous image. Each project embeds its own copy.

The Library panel has two parts, switched at its top: **Symbols** (the symbols, as before) and
**Media**, with the count of what it holds: every picture, video and sound brought into the
document, so they can be placed on the timeline and animated over, as a video editor's media bin.
The Library panel is one list, filtered at its top: **All** (the symbols, then the media, the
default), **Symbols** (the symbols only) and **Media**, with the count of what it holds: every
picture, video and sound brought into the document, so they can be placed on the timeline and
animated over, as a video editor's media bin. Under All the well shows whichever is chosen, a
symbol or an asset, and the bar under the list is the symbol's, with Import added, until an asset
is chosen.
A video is listed only here, not among the symbols, and its hundreds of pictures are not listed
one by one; an image is any bitmap of the library that no video shows; a sound is any sound no
video owns (a video's own sound goes with its clips). The well above the list shows the chosen
asset's first picture (a waveform icon for a sound) with its name, kind, size and length; the list
has the same search box, Videos, then Images, then Audio, each row with the film, bitmap or
waveform icon, its size and length when pointed at. Under it are Import (File > Import > Import to
Library), Place at the playhead and Delete. Delete takes a picture out, a video with the pictures
no other symbol shows, or a sound, and is refused while anything on a timeline shows or plays it.
With nothing there it says to import pictures, videos and sounds or drop them on the window.
A sound (WAV, MP3, Ogg Vorbis or FLAC) imported to the Library is decoded on the audio worker and
added on its own; imported to the stage it starts at the playhead on a new layer, as File > Import
Sound does. Dragged out of the list onto a row, it starts at the frame under the pointer on that
layer, beside the frames there (any layer but a locked one, a folder or the camera), or below the
layers on a new one.

Pictures and videos come in three ways: the Media section's Import button and File > Import >
Import to Library (a picture is read on a thread of its own and added as it is; a video opens
the Import Video dialog with Add to the Library only ticked); File > Import > Import Image and
Import to Stage (a picture also goes on a new layer at the playhead, in the same undo step, as
Import Sound and Import Video put theirs on the timeline; a video opens the dialog to go on the
stage); and dropping the files on the window while a document is open. Import Image's picker
offers only pictures; the others offer pictures, videos and Flash files together. A picture the
Library already has is not added twice.

**Placing a clip.** Drag a row out of the list: its name follows the pointer. Over a layer's row
in the timeline an outline shows the frames the clip will take from the frame under the pointer
(over the names column, from the playhead); over the empty row under the last layer the whole row
is tinted for a new layer. Let go and the clip is placed, as one undo step, fitted to the stage
and centred, and its layer becomes the active one with the playhead on its first frame. On a
layer it replaces the frames it covers, as a dragged keyframe does (a drawing it cuts keeps the
frames either side). A row that cannot take a clip (locked, a folder, the camera, a reference or
a raster layer) is outlined in red and takes nothing. A new layer goes at the bottom of the
scene, under the drawing, named after the asset, and shows the video whole (a layer's Opacity, or
Shift with a click on its eye, makes it see-through to trace over). Let go on the stage, or double-click the row, or Place at the playhead, and the
clip goes on the active layer at the playhead (a new layer when the active one cannot take it).
A video lasts one frame per picture and plays once; a picture lasts to the end of the scene, at
least a second.

**Clips on the timeline.** A keyframe showing one video or picture of the Library is drawn as a
clip: a violet bar for a video, a warm one for a picture, with the asset's name along it (kept in
view when a long clip is scrolled into). Over either end of a clip the pointer becomes a
column-resize arrow. Dragged by its body it moves, to another frame or another layer's row, as any
keyframe; its right edge trims its end (lengthened past the video's last picture, it holds it); its
left edge trims its start, the video editor's in point: the end stays, and the video starts that
many frames further in, so every picture stays on its frame. Dragged back left it shows the
earlier pictures again, down to the first; past that, or onto another keyframe, it is refused and
the status line says why. A drawing's first frame is still where it is grabbed to move it.

**Moving things freely.** Clips and sounds are picked up and moved as in a video editor: the
pointer is an open hand over a clip's body or a sound's bar, and a closed one while it is held.
A sound's bar is dragged like a clip, along its row, onto another layer's row (it starts there
beside that layer's frames; another sound already starting on that frame refuses it), or onto the
empty row under the layers, where it gets a layer of its own named after it; the bar's outline
shows where it will land, red over a row that cannot take it. A keyframe, a clip or a drawing,
dropped on that empty row moves onto a new layer at the bottom too, named after the clip (or its
old layer), leaving its frames empty where it was. Each move is one undo step; a video's sound
moves with its clip.

**A video's sound.** A video comes in with its sound, read by ffmpeg with the pictures and kept in
the project with the document's other sounds. It belongs to the video, not to a layer: wherever a
clip of the video is, its sound plays in step with its pictures, so moving the clip, trimming its
end, or trimming its start (the sound starts as far in as the pictures do) needs nothing else.
Pressing Play inside a clip plays from where the playhead is in it, not from the clip's start;
moving the paused playhead is silent; a hidden layer, a muted timeline, or a clip set to a
single frame or played backwards is silent. The clip's bar shows the sound's waveform, faintly,
under its name. Exported movies (MP4, QuickTime and the ffmpeg containers) mix it in where the
clips are. The Library says how long a video's sound runs when pointed at, and deleting the video
deletes its sound unless a sound layer plays it too. The sound is left out, with the reason in the
status line after the import, when the video has none, when it is larger than one sound may be, or
when the pictures are taken at another rate than the document plays them (the video would play
faster or slower, and the sound would not keep in step).

Not built: dropping a file from the Finder straight onto a timeline row (a dropped file goes to
the Library), a strip of thumbnails along the clip, a video's sound in published SWF and HTML5
files and in a saved `.fla`, a video's sound when its pictures change its speed, and cutting a
clip in two at the playhead.

## Info panel

Size and position of the selection, and under Pointer the stage position and the color of the
topmost shape there (its fill, the start of a gradient, or its line when it has no fill), found by
hit-testing the frame rather than reading pixels. Layouts saved before the panel existed get it
added next to History when they are opened. Like any side panel it can be closed (Window > Info
opens it again), floated or collapsed to the strip.

## Camera

The Camera tool (in the "…" list) adds the scene's camera layer, above the others and drawn in orange in
the timeline, the first time it is picked; the camera then looks at the stage as it is. With the tool
in hand a frame on the stage marks what the camera sees at the current frame (turned and smaller or
larger as the camera is), and dragging moves the camera the other way, so the picture follows the
pointer; each drag, and each edit in Properties (X, Y, Zoom in percent, Rotation in degrees), keys the
camera at the current frame as one undo step. A keyframe inside another splits it, and "Move to the
next keyframe" (with an Ease) is the camera's motion tween, also available as Create Motion Tween in the
timeline. A button in the bar above the stage (shown when the scene has a camera) previews the picture
through the camera; the preview cannot be edited, and the stage is otherwise drawn and picked in the
scene's own coordinates whatever the camera does. Removing the camera removes its layer. Known gaps: a
camera keyframe does not follow frames inserted at the end of the movie (the last keyframe runs to the
end the movie had when it was set), "attach to camera" for a layer that should not move with it, and
the camera's color effects. Nobody has used it by hand yet.

## The application menu

On macOS the first menu, named Flare, holds About Flare, Preferences (Cmd+,), the system's Services,
Hide and Quit, as other Mac applications do; About and Preferences are not repeated in Edit and
Help there. Elsewhere Preferences is in Edit with Ctrl+, and About in Help. About opens Flare's
window with the version and links to GitHub and Discord.
