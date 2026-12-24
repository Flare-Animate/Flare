# Snap Align

Status: accepted

## Context

Animate's smart guides line a selection up with the artwork around it while it is moved. Flare
snapped only to the grid and to guides, so a box could not be lined up by eye with another's
edge or centre. AniCraft's snap engine (its ADR 0076) orders snapping by points, guides, lines,
grid and pixels, and measures its reach in screen pixels; its parity document lists Snap Align as
not built, so the alignment here is new.

## Decision

**The library** (`flare_tools::snap_align`, in the editing layer) is pure geometry on emath
rectangles and knows nothing of the workspace:

- `align(moving, targets, settings, zoom)` returns the correction to add to a move and the guide
  lines for the box after it, or `None`. Each axis is corrected on its own, to the nearest line-up
  of the box's left, right and centre (or top, bottom and centre) with an edge or centre of a
  target, within `tolerance / zoom` stage units. A near match is taken before a far one, so the
  tolerance is a screen distance and feels the same at every zoom.
- A line is drawn for every line-up, including one that was already exact, spanning both boxes
  along the other axis. Lines at one place merge.
- `align_targets(document, scene, frame, exclude)` gathers the bounds of the art on the frame, on
  layers that show, leaving out the selection, folders, guide and camera layers and masks.

**Bounds.** At most 2,000 targets are compared on one drag frame (the rest are not looked at) and
at most 64 lines come back. Non-finite boxes and a zoom that is not positive are refused. Nothing
is stored: the lines and the correction are computed from the drag each time.

**Preferences.** `AlignSettings` (on or off, edges, centres, and the reach: Must Be Close 3 px,
Normal 6 px, Can Be Distant 12 px) is the editor's preference, kept in the preferences file as
`snap_align`. It is never in the document or its undo history.

**The workspace** (`flare-animate`): the move drag takes the grid-rounded pointer travel
(`move_delta`), then `snapped_move` corrects it with Snap Align, so the stage preview, the release
and the drawn lines all use one function. The stage's zoom is kept each frame in
`Display::stage_zoom`. A line-up wins over the grid; the grid rounds the move when none is found.

**Menus.** View > Snapping holds Snap to Grid (moved there from the top of View), Snap Align, its
edges and centres, and the three reaches. The stage bar's snap button is still Snap to Grid.

## Consequences

* Only moves line up. Scaling and skewing with Free Transform do not, and the transformation point
  is not a line-up point; both are listed in UI.md as not built.
* The command line and MCP have no pointer, so they do not have Snap Align (SURFACES.md records it);
  they move by number, exactly.
* Cost is linear in the art on the frame, capped at 2,000 objects per drag frame, and is computed on
  each frame of the drag. It has not been measured against the performance budget in
  docs/PERFORMANCE.md on a large document; that measurement is the next step if a drag stutters.
