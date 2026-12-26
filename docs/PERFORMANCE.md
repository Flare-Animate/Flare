# Performance

How the editor stays responsive, what was measured, and the rules new work follows. Numbers
are from one development machine (release profile, criterion, medians); they show where time
goes and what a change bought, not what any other machine will do.

## Rules for new work

1. **Measure before optimizing, and keep the benchmark.** A change that is justified by speed
   comes with a benchmark that shows the before and after (`cargo bench -p <crate>`), and the
   commit message quotes both. Benchmarks use deterministic fixtures built outside the timed
   section. A result that regresses a neighbouring case is reported, not hidden.
2. **Nothing slow runs on the UI thread.** Drawing a frame, reading or writing a project, and
   publishing run on workers (`flare-runtime`). The UI hands over an immutable
   snapshot and polls for the result. A new slow operation (export, import, publish, a new
   effect) is a new job type there, not a blocking call in a handler. A file picker is one of
   these too: it blocks until the person answers, so the desktop app runs it on a thread of its
   own (`flare_platform::jobs::ask`) and the answer comes back through the event loop. Opened
   on the UI thread, the window stopped painting and on some desktops the picker stayed blank
   until it was touched. A question the person must answer before anything else (unsaved work
   on quit) is a `flare_ui::dialog` box in the window, never a system message box: one opened
   from the window's event handling held that handling until it was answered, and on Windows it
   could open behind the frameless window, which then stopped responding with no way to reach it.
3. **Share, do not copy.** Documents are immutable snapshots made of shared parts (`Arc`
   shapes, spans, names, layer lists). An edit copies the part it changes. Take a snapshot
   with `EditorSession::snapshot` to give work to another thread.
4. **Draw what is visible, at the resolution shown.** The stage texture is the visible part of
   the stage and its pasteboard at screen resolution, never the whole stage at one pixel per unit,
   so it is never more pixels than the stage panel has. Anything new
   that draws takes a `Viewport`.
5. **Reuse identical work.** A frame is keyed by what it draws (`Frame::signature`) and by the
   very document snapshot it was drawn from, so held exposures and loops are rendered once and
   undo and redo bring back pictures already drawn without drawing them again (the cache holds
   the snapshot, which also keeps its address from being reused). Caches have a byte budget and a size cap, and drop
   entries of document states that can no longer be shown.
6. **Every unit of work is bounded** (see `ENGINEERING.md`) and uses threads only above a
   measured size: below it, starting workers costs more than it saves.
7. **Stale results are dropped, not shown.** Jobs carry ids; only the newest request's result
   is installed. A result for a document that changed must not replace the user's work.
8. **Tests run both ways.** Background code has an inline mode (same code path, no threads) for
   deterministic tests, plus tests that exercise the real workers.

## What was measured

| Case | Before | After | Change |
|---|---|---|---|
| Rename one layer, 5 000-layer document | 5.3 ms | 0.2 ms | structural sharing, one validation per batch, pre-sized validation sets |
| Move 100 spans, 5 000-layer document | 620 ms | 0.5 ms | same |
| Validate a 5 000-layer document | 376 us | 136 us | sets sized up front |
| Idle UI frame, 5 000 layers | 3.2 ms | 0.1 ms | timeline paints only visible rows |
| Idle UI frame, 1 000 selected spans | 0.86 ms | 0.14 ms | selection bounds cached per document state, one pass for validation |
| Render 1280x720, 100 shapes | 1.36 ms | 0.9 ms | premultiplied path, no extra conversion passes |
| Render 1280x720, 5 000 shapes | 6.3 ms | 3.4 ms | 4 rasterizer threads (only above 800 shapes) |
| Render 1280x720, 20 000 shapes | 23 ms | 8.6 ms | same |
| Undo then redo, 5 000-layer document (`cargo bench -p flare-editor`) | 6.6 ns | unchanged | a pointer swap of shared snapshots; what undo costs on screen is the redraw, which the picture cache now skips for states shown before |
| Open / save 10 000 shapes | 31 ms / 61 ms | unchanged | measured; not worth a new format yet |
| Brush outline rebuilt for the live preview each frame (`BrushStroke::sides`, release build): 2 000 samples / the 8 000 cap, shaky line, Smoothing 0 | n/a | 0.6 ms / 3.0 ms | the preview draws the committed outline instead of a ribbon of the raw points; a spiral at the cap is the worst seen, 4.2 ms, and Smoothing 2 roughly halves each |
| Textured brush preview each frame (`BrushStroke::pieces`, release build, a wavy line at width 30, Smoothing 0): 2 000 samples / the 8 000 cap, Plain against Chalk (18 strands, grain 0.62) | n/a | 1.4 / 6.3 ms against 3.7 / 10.4 ms | breaking the outline into strands costs about as much again as building it; the strands are thinned along a long line so one stroke stays under a quarter of the segment limit. The brush gallery builds all 16 built-in swatches each frame it is open: 0.43 ms together |
| Onion skin on a 1280x720 stage of 100 shapes (`cargo bench -p flare-render -- onion`, release build): 8 / 16 / 24 ghosts | 25.6 / 48.8 / 73.0 ms | 15.9 / 29.9 / 43.5 ms | each ghost is tinted and faded in place instead of being copied twice, and the tint skips empty pixels; with the frame alone at 0.7 ms, drawing a ghost's shapes is a small part of its cost. This is what let the limit go from 8 frames a side to 12: 24 ghosts now cost less than the old 16. The drawing is on the render worker, and the result is cached |
| Onion skin while stepping through the frames (`cargo bench -p flare-render -- onion_step`, release build, 1280x720 stage, 100 shapes, every frame different, 8 / 24 ghosts): each step draws the frame and the ghosts | 33.8 / 102.4 ms (every ghost drawn again) | 10.3 / 32.6 ms | the render worker keeps the ghost pictures it drew (`OnionCache`: at most 32 ghosts and 96 MiB, least recently used dropped first, kept for the document they were drawn from, so an edit draws them again), and a step draws only the ghost that came into the range. What is left is the composite of each ghost (about 1.5 ms each at this size) and the frame itself (about 1 ms). Ghosts drawn as outlines are not kept |
| The Magic Wand (`cargo bench -p flare-tools --bench magic_wand`, release build), a disc on a plain ground picked from the ground: 1920x1080 / 4096x4096 (the largest bitmap a document holds), picking through neighbours, picking across the picture, the soft edge of a clear | n/a | 12.8 / 85.8 ms, 6.0 / 45.7 ms, 22.6 / 183 ms | at the largest size a clear (soft edge, rebuilding the pixels and hashing them) is about a quarter of a second, so picking and clearing are jobs on the runtime's pixels worker, not calls in the click handler; the stripes drawn over the stage come back with the pick at most 1024 pixels a side, so the window never turns a 16-megapixel mask into a texture. The soft edge is a two-pass chamfer distance, the same cost whatever shape the area is |
| Blur, Smudge and the Raster Brush (`cargo bench -p flare-tools --bench blend`, release build), stripes at 1920x1080 / 4096x4096: the dabs of one frame's stretch of a drag (30 units, Blur at size 80, Smudge at 30, the Raster Brush at 20 with half mix), starting a stroke, and the edit that shows it (the new bitmap and its hash); and the Raster Brush starting on an empty layer, on a clear bitmap the size of a 1920x1080 stage | n/a | Blur 1.07 / 1.07 ms, Smudge 0.21 / 0.21 ms, Raster Brush 0.16 / 0.16 ms; start 0.16 / 1.5 ms; edit 4.9 / 40 ms; Raster Brush start on a new bitmap 0.56 ms | the dabs are cheap, since they touch only the tiles the stroke reaches, but every edit copies and hashes the whole bitmap. So the whole stroke runs on the pixels worker: the window sends it the samples each frame and applies each edit as it comes back, and the worker makes the next edit only once the last is applied. A small bitmap shows the stroke every frame; the largest about twenty times a second, and the window never waits. A stroke keeps 12 bytes per pixel it reaches, besides the copy of the bitmap it works on; a Raster Brush stroke on a new bitmap holds two copies of a clear stage-sized one (8 MB each at 1920x1080), and the largest bitmap a document holds bounds that |
| Tracing a painting into shapes, as a raster layer becomes a vector one (`flare_tools::trace::trace_colors`, release build, measured once with a throwaway test): a 3840x2160 painting (a 1920x1080 stage at two pixels a unit) of a dense checker of gradient bands, a hard case | (new) | 2.0 s, 39 colors | on the pixels worker with a spinner in the Layer tab; most of it is outlining each color's stacked set, which covers the picture's box once per color, so a picture with fewer colors or a smaller painted area takes less |
| The swatches of the Brush's raster presets (`flare_tools::blend::raster_swatch`, release build, measured once with a throwaway test): all eight at 400x64 pixels | (new) | 9.8 ms together | on the window's thread, made once each and kept as textures (at most 24), tinted where they are drawn so a new fill color makes none; the brush in hand's swatch is made again only when its options change, about 0.6 ms |
| Convert to Bitmap (`cargo bench -p flare-runtime --bench to_bitmap`, release build): one keyframe of 200 ellipses over 1920x1080 / 4090x4090 (about the largest bitmap a document holds) drawn, trimmed, hashed and made into the edit | n/a | 8.2 / 59 ms | too long for a click on the largest, so the window hands it to the pixels worker and applies the edit when it comes back, if the document is still the one it was made for. The selection is drawn once, into a picture no larger than a bitmap may be |
| A sound's waveform (`cargo bench -p flare-audio`, release build), the longest sound kept (ten minutes of 48 kHz stereo): summarised once / one 1 600-column timeline row at the default zoom / the same row with all ten minutes across it | n/a | 283 ms / 5 us / 0.46 ms | the summary is made on the decoding worker, beside the decode, never while drawing; a row reads only the columns in view from it |
| The reference mannequin (release build, M1 Pro): the body's surface built, skinned and projected / shaded at the panel's size (300 x 380) / at 600 x 760 / one step of a drag of the hips with both feet pinned | n/a | 0.23 ms / 2.6 ms / 7.4 ms / 3.6 us | each picture is made again only when the figure, view or size changes, and the stage's copy is at most 1400 pixels a side (stretched beyond), so a pose drag costs one or two pictures a frame, inside a 16 ms frame; it stays on the UI thread |
| The Google Fonts catalog (release build, M1 Pro; 1 953 families): reading it, then the families that are not installed | n/a | 1.1 ms, then 0.9 ms | once each, on the UI thread when the font list arrives. Downloading a family takes seconds and never runs there: a thread per family on the desktop, `fetch` in the browser. `flare add-text` with Lobster (one file) or Roboto (two variable files, about 1 MB) took about 2 s on the machine measured, process start included, and is read from the cache after |
| Copying the mannequin's pose from fourteen marks on a picture (release build, M1 Pro; every way each line may lean tried and posed) | n/a | 21 to 24 us | well inside a frame, so Copy Pose runs on the UI thread; the picture itself is read and made smaller on a thread of its own, never the UI thread, and its texture is at most 2048 pixels a side |
| Finding the person's pose in a picture (release build, M1 Pro; MoveNet Lightning on RTen, two or three looks of 192 by 192, two photographs 462 x 900 and 960 x 1200 and two pictures of the mannequin 480 x 640) | n/a | one look 10 to 12 ms; a picture 35 to 55 ms; loading the network once 7 ms | on the thread that reads the picture, never the UI thread; in the browser it runs where the picture is read, on the one thread there is. The tests build RTen and `flare-pose` optimized, as unoptimized a look takes seconds |
| Layer effects (`cargo bench -p flare-fx`, release build, M1 Pro), one node over a 1280x720 picture of a disc: Blur / Drop Shadow / Glow / Adjust Color / Tint / Opacity / Over / Snow (300 flakes); and a Drop Shadow then Snow at 1920x1080 | n/a | 29 / 18 / 15 / 1.3 / 1.2 / 0.47 / 0.42 / 0.14 ms; 42 ms | a blur is three running-sum boxes each way, so its cost does not grow with the radius; a shadow and a glow blur only the alpha, about a quarter of the work. Effects run where the frame is drawn, on the render worker, never the UI thread, and the picture is cached like any other (a held drawing with a shadow is drawn once; one with snow is drawn each frame). A held slider redraws the stage once per change, about a frame's time at this size with one shadow; the picture is the stage panel's size, not the stage's |
| The Selection tool's pointer mark (`cargo bench -p flare-tools --bench reshape`, release build, M1 Pro): what a press would take, asked each time the pointer moves, in a keyframe of 100 / 1 000 / 10 000 merged pencil lines of 24 points, the pointer away from them / among them | 313 us / 3.1 ms / not measured, away | 4.3 / 41 / 660 us away; 5.3 / 47 us among (100 / 1 000) | a straight edge is measured exactly without also sampling it as a curve, and a shape whose points and handles are out of reach is passed over before its edges are looked at; the mark is worked out again only when the pointer, the frame, the selection or the document changes |
| A video brought in (release build, M1 Pro), 240 pictures of 960 x 540 (about 500 MB): making the batch (each picture hashed and kept once, the symbol and the layer) / applying it / the dialog's plan, with those pictures in the library / evaluating a frame of the video | n/a | 331 ms / 0.16 ms / under 1 us / 18 us | the reading (ffmpeg's pictures taken a picture at a time from its pipe) and the batch are made on a video worker of the runtime's own, so a long import holds up neither a save nor a redraw; only the apply is on the UI thread. The dialog plans again every frame, which is arithmetic over the library's sizes. ffmpeg's own decoding time was not measured here: it was not installed on the machine measured |

Seven threads were no better than four (20 000 shapes: 9.2 ms against 8.6 ms) and slower on
small frames (100 shapes: 2.0 ms against 0.9 ms), so the cap is four and the threshold 800.

## Merge Drawing and tapered strokes

`cargo bench -p flare-tools --bench reshape -- merge/ --quick` measured the time to plan a line
crossing 100 of the benchmark's 24-point strokes. Planning took 0.70 ms with 100 strokes on
the layer and 2.16 ms with 1,000. The new line must yield 101 pieces in each case. The plan
limits intersection work to one million comparisons and rejects an oversized edit as a unit.
The same run measured the two sides of a tapered brush stroke at width 8 and smoothing 2.
Two samples took 3.45 µs and 2,000 took 116 µs. These are release measurements on one machine.

## Libraries: where they are used, and why not elsewhere

- **The Paint Bucket's area search** runs on the UI thread, on the click, because it is one
  short piece of work and the next frame should show the fill. It draws the lines that could
  close the area into a mask at the stage's on-screen detail (at least one pixel per stage unit,
  at most four, at most 2 097 152 pixels), floods it a run of a row at a time, and grows the
  lines and the area back with a sliding count along rows and columns rather than a distance
  transform. Measured (release build, `click_with_tool` on a 1920 x 1080 stage): a ring nearly
  the size of the stage, 18 ms at 100%, 200% and 400% (the pixel cap holds it there; it was
  65 to 140 ms with a chamfer distance transform, a pixel-at-a-time flood and a 4 194 304-pixel
  cap); a 300-unit ring as in a sketch, 1.0 ms at 100%, 3.4 ms at 200% and 12 ms at 400%.
  Drawing the mask is 0.1 to 2.6 ms of that. If it ever has to search more, it becomes a job.
- **i_overlay** (polygon booleans, no default features, so no threads of its own) is used by the
  Eraser (`flare-tools/src/eraser/cut.rs`): a fill loses the area the eraser covered (a difference
  of polygons) and a line loses the stretches inside it (clipping lines by a polygon). It runs on every
  frame of a drag, on the stretch the pointer moved since the last frame only, and only on the
  shapes whose bounds that stretch meets, so the cost does not grow with the length of the drag.
  Measured (release build, a 20 px eraser crossing a closed filled shape, 60 frames): 0.12 ms a
  frame on a 500-point shape, 0.54 ms on 2 000 points and 2.1 ms (worst 3.2 ms) on 8 000, the
  brush's sample cap, so it stays on the UI thread. A straightened drag is cut once, on release.
  The vector eraser's Segment type (`flare-tools/src/eraser/segment/`) does more on each frame:
  for each shape the stretch touches it finds what crosses it on its layer (only the shapes whose
  bounds meet it), then splits a line where their edges meet it or slices a thin fill along them
  with i_overlay. Measured (release build, `measure_segment_erasing`, run by hand: a 20 px tip
  across a 120-point stroke crossed by 60 others of 40 points, 60 frames): 0.87 ms a frame, so it
  stays on the UI thread too. Modify > Combine Objects is the next place it fits.

- **bytemuck** is used for pixel buffers (`flare-render`): reinterpreting RGBA bytes as pixels
  without copying. It is the right tool wherever a buffer changes shape without changing
  content.
- **Threads and SIMD for rasterizing** come from `vello_cpu` (its `multithreading` feature,
  which uses rayon internally, and its own SIMD kernels).
- **rayon** has one site of Flare's own: GIF export (`flare-runtime`), where every frame is
  drawn and colour-quantized independently. Frames are made a few at a time on a pool of every
  core but one (at most eight; the window keeps one), and written in order, so the bytes are the
  same whatever the thread count (a test checks 1, 2, 3 and 8). Measured on a busy 30-frame
  movie in release: 0.171 s on one thread, 0.088 s on four. It is a desktop-only path; the browser
  has no threads to give and makes the frames one at a time.
  **MP4 export does not use it, by measurement:** per frame at 1280 x 720 the picture is drawn in
  1.4 ms (7%), converted to YUV in 2.7 ms (14%) and encoded in 15 ms (79%), and the encoder has
  to see the frames in order. `wide` for the conversion would save at most a tenth of an export
  and is not worth a dependency yet.
- **rtrb** carries sound commands from the window to the audio callback (`flare-platform`): a
  lock-free queue of 256 commands. The callback owns the mixer outright, takes the commands
  waiting at the start of each buffer in order, and never waits for anything. Before this the
  mixer sat behind a mutex the window also took, and a buffer that met the lock held was
  silent (a dropout). A full queue drops the newest command and returns false rather than make
  the window wait. One thing is still on the callback thread: a sound that finishes drops its
  `Arc`, which frees memory only if it was the last owner (the window keeps the decoded sound).
- **rubato** resamples a sound whose rate is not the device's (`Audio::resampled`, an FFT
  resampler over the whole sound). The mixer takes only sounds at its rate, so a sound of
  another rate is resampled on a worker thread (`flare-platform`) before it is queued, and
  the copy is kept (64 MiB at most) for the next play; the window thread never resamples. The
  first play of such a sound starts late by as long as the resampling takes; the SWF and MP4
  exports resample on their own worker threads. This replaced three hand-written linear
  interpolation loops, which aliased when lowering a rate. Not measured: the resampling time
  of a ten-minute track.
- **zerocopy, rkyv, lz4_flex, encase, half** are not used and not planned. The project file's
  records are CBOR, compressed with zstd (see ARCHITECTURE.md); at 10 000 shapes the old JSON
  opened in 31 ms and the new records are a seventh the size, so reading numbers in place is
  not justified by measurement. `encase` and GPU-layout types would arrive with a GPU renderer.
- **kurbo** is already in the tree through `vello_cpu` and is used as `vello_cpu::kurbo`; it is
  not a direct dependency. The code that converts curves for XFL and SWF is hand-written and
  tested, and is the place to look if a curve routine is ever wrong or slow. **tracing** is what
  the performance work will want for spans around render, export and save, and goes in with it.
  **smallvec, indexmap, slotmap, hashbrown, bumpalo** have no site yet.
- **winit** is a direct dependency because the desktop app owns the event loop and window. It
  must stay in the same version family as `egui-winit`; the tree has one copy.

## Not yet done

- Region-limited recomputation inside a frame (only the changed area) and tile caching.
- Onion skin composites every kept ghost over the whole picture (about 1.5 ms each at 1280x720);
  a ghost's bounds would limit that to where it is drawn.
- A priority scheduler and cancellation of a frame already being drawn (a newer request
  currently waits for the current one to finish; stale results are dropped).
- Memory budgeting across all caches and history together (each has its own limit; the undo
  history holds at most `MAX_UNDO_PIXEL_BYTES`, 2 GiB, of pictures no later state shows, since a
  stroke on a painting keeps the whole picture it replaced: 33 MB for a 1920 by 1080 stage at
  two pixels a unit).
