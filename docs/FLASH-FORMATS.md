# Flash formats: what Flare reads, and how that was checked

What Flare imports from the legacy Flash family, which samples were run through it, and what is
still missing. The surfaces (desktop, browser, `flare`, `flare-mcp`) are in
[SURFACES.md](SURFACES.md); the reference sources and their licences are in
[BACKLOG.md](BACKLOG.md).

Checked on 2026-11-05 with the `flare` command line (`flare import <file> <out.flare>`), against
the Ruffle test corpus vendored at `third_party/ruffle` (MIT OR Apache-2.0). Nothing from that
corpus is copied into this repository; it is read in place.

## Status by format

"Verified" means the reader ran on real files and the result was checked. "Spec only" means the
format is known from notes but no real file was checked by hand. "Not built" means no reader.

| Format | Reader | Status | Checked against |
|---|---|---|---|
| SWF, uncompressed (`FWS`), zlib (`CWS`), LZMA (`ZWS`), any version | `flare-import` `swf/` | Verified for shapes, sprites, placements, names, stage, rate, background. Missing End records repaired (below). Other tags reported, not imported. A Flash 3D engine's scripts are recognised and named (below) | 5,046 `.swf` files; see results |
| SPL (a SWF with a splash extension) | the SWF reader (the bytes decide) | Verified on one file; offered by name in the open dialogs since 2026-11-13 | 1 `.spl` file |
| Modern FLA (a ZIP of XFL parts, CS5 and later) | `flare-import` `xfl/`, `source.rs` | Verified: every zipped `.fla` in the corpus is read without a crash; a ZIP wrapper containing exactly one nested `.fla` is also imported (synthetic tests); many report unsupported items | 1,256 zipped `.fla` files; synthetic wrapper tests |
| XFL folder and `.xfl` stub | `flare-import` `xfl/` | Verified by the existing `xfl*` tests | the XFL test suite (not the corpus) |
| XFL motion tweens on instances, classic (`motion`) and motion object (`motion object`) | `flare-import` `xfl/timeline.rs`, `xfl/motion/` | Classic: a linear transform tween with the frame's `acceleration`. Motion object: the `AnimationCore` curves of X, Y, rotation, skew X and scale are sampled into one keyframe per frame (`tests/xfl_motion.rs`), so the motion follows the file's handles. Unsupported time maps, skew Y, colour and filter curves are reported, and a tween over 4096 frames stays linear | one real sample, Flashbang's `audio/sound2.fla` (see the motion section below) |
| XFL library bitmaps (PNG and baseline JPEG) and `DOMBitmapInstance`, read from `bin/` through `bitmapDataHRef` | `flare-import` `xfl/entry.rs`, `xfl/elements.rs`, `bitmap.rs` | Verified on synthetic fixtures (`tests/xfl_bitmaps.rs`) and on Flashbang's real FLAs (below). Animate's own lossless payload (`bin/M *.dat`, starts `03 05`) is decoded (`flash_bitmap.rs`; layout below). 8-bit palette payloads and CMYK JPEG are not imported | none of the Ruffle corpus FLA zips has bitmap items |
| XFL export of library bitmaps: a `DOMBitmapItem` in `media` whose lossless PNG is `LIBRARY/<name>.png`, a `DOMBitmapInstance` naming it, and a `BitmapFill` naming it by its item name (`bitmapPath`, `bitmapIsClipped`) with a matrix in SWF units (a pixel is 20 twips, as the importer reads it) | `flare-export` `writer/bitmaps.rs` | Round trip through `flare-import` tested (`flare-export/tests/xfl_bitmaps.rs`): pixels, fill matrix and instance placement come back. **Not confirmed against Animate:** no Animate-written file with bitmaps was available, so the element and attribute names are the ones the importer reads (and the names Animate is known to use in its `media` list), not checked against Animate's output; a fill's smoothing flag and a bitmap instance's warp are not written. An edited export never writes over an original library file: a bitmap is written under a new name beside it, and the original stays as it was | none |
| Legacy binary FLA (Flash 5 to CS4, a compound file with a `Contents` stream) | `flare-import` `legacy/` | Stage, frame rate, background, library names/types and layer names/visibility/lock state are read. Layer scanning has synthetic tests; artwork and keyframe contents are not read. Import has a warning | 159 compound files in the corpus; `btnstrob.fla` (a real MX 2004 file, from the lifeart reference's fixtures) |
| FLA `Contents` layouts other than the ones in `legacy/layout.rs` | none | Refused with the stream names and the format number | 5 synthetic fixtures from the lifeart reference (see below) |
| SOL (AMF0 local shared object) | none | Not built | 7 `.sol` files in the corpus, not run |
| `.as`, `.asc` (ActionScript text) | none | Not built; both refused by name (`.asc` names Flash Media Server, where its code runs) | 4,728 `.as` files in the corpus, not run |
| ActionScript bytecode and side files: `.abc`, `.aso`, `.swd`, AMF `.amf` | none | Refused by name: bytecode is code for the Flash virtual machines, which Flare keeps as data and does not run; `.swd` is a debug file beside its `.swf`; AMF carries server messages | none |
| SWC (component library) | `flare-import` `source.rs` | Built: the `library.swf` at the archive's root is imported as a movie; the `.swc` itself is not kept (a note says an export rebuilds from what Flare understood). Synthetic tests | synthetic `.swc` fixtures |
| SWT (a Generator-templatized SWF) | the SWF reader (the bytes decide) | Built; offered by name in the open dialogs. Synthetic tests | synthetic `.swt` fixtures |
| FLP (Flash project, an XML list of the files beside it) | `flare-import` `source.rs` | Built: the file Flash opens by default (`flashDefaultFile`, else the first listed `.fla`/`.xfl`/`.swf`/`.swc`) is imported from beside the `.flp`; the other files are counted in a note; a reference leaving the project's folder is refused. Read whole (browser, MCP) it is refused naming the document to open. Synthetic tests | synthetic `.flp` fixtures |
| FLV (Flash Video) | `flare-import` `video.rs` through `flare-ffmpeg` | Built: read like any movie, one picture a keyframe; the sound is not imported. The doc said "not built" until 2026-11-13; the row was stale, the reader was not | none of the corpus's 24 `.flv` were run by hand; the reader is exercised by the movie tests |
| Adobe's MP4 profiles | `flare-import` `video.rs` | `.f4v` and `.f4p` read as movies; audio-only `.f4a`/`.f4b`, the `.f4f` fragment and the `.f4m` manifest are refused by name (audio comes in through sound import) | synthetic classification tests |
| MP3 and other sounds (WAV, Ogg Vorbis, FLAC) | `flare-runtime` `sound_layer` (decoded audio) | Built as sound import, not project import: a sound joins an existing project as a layer with one cue (`flare sound-import`, the desktop and browser Import > Sound). A sound is not a document, so it is not in the project-import list | the sound import tests |
| JSFL | none | Refused by name: a `.jsfl` script runs inside Animate and is not an animation | 1 `.jsfl` file in the corpus, not run |
| ZXP, MXP, ANE (Animate extensions) | none | Refused by name: a `.zxp` or `.mxp` installs a panel or plugin, and a `.ane` is compiled native code a runtime loads; none is an animation | none |

## The SWF repair pass

Flash Player plays some movies whose tag blocks have no End record, either the movie's own or a
sprite's. The `swf` crate, which Flare uses, requires the record, so these movies failed.
`flare-import/src/swf/repair.rs` walks the tag stream once, with its own stack, and:

- adds the missing End record to a block, and sets the length of a sprite that gained one;
- drops a single stray byte at the end of a block, as Flash Player does;
- refuses a sprite nested more than 32 levels deep. The `swf` reader recurses once per level, and
  a file of nested sprite headers would run out of a 1 MiB stack. This is a bound on a known
  recursion, not a fix for the Windows report in issue #117 (see below);
- refuses a tag that runs past its block, as the reader would.

When a movie needed an End record, the import says so with an Info note. Before this pass, 110
corpus movies failed with "unexpected end of file" in a sprite or at the top level. 109 of them
now import; the one left is in the gap list below.

## Flash 3D engines in a movie

Flash 3D games (Flare3D, Alternativa3D, Away3D, Papervision3D; issue #230) keep their engine as
compiled ActionScript 3 in DoABC blocks, and their scene and texture data as embedded binary
blocks. Flare does not run scripts, but the import says what a movie is written against: each
DoABC block is read with the swf crate's ABC reader and the engine is named from the package
prefixes the code itself carries (`flare.*` for Flare3D, `alternativa.*` for Alternativa3D, and
so on), with Stage 3D use (`flash.display3D.*`) reported when no engine names itself. The note
appears on every surface, because import diagnostics do. At most 32 blocks are read per movie
and the rest are counted; a block that cannot be read is counted, not fatal. Naming the engine
is the first step for someone re-hosting or patching an old 3D game. Running such a movie is
Ruffle's job (Test Movie uses an external Ruffle), and Flare imports the movie's 2D artwork as
it does for any SWF.

The next step is `flare-as3`, on the command line (`flare scripts`) and the MCP server. It
lists the classes the blocks define, with each member's type, value or signature as the
bytecode records them; writes one class out as an ActionScript declaration, with each method
body listed as instructions when asked; lists the strings the scripts carry, with what uses
each one; and replaces strings, the usual patch for an old game whose server has moved. A
patch walks the movie's tags at the byte level and, in each block that has the string,
rewrites only the string section of the constant pool: every index, every other byte of the
block and every other tag stays as it was, and the movie keeps its compression (zlib, LZMA or
none). A string the code also links by (a class, package, property or method name) is refused
unless renaming is asked for, since the code finds things by those names; a string found
nowhere, or one in a block that cannot be read, refuses the whole patch. Bodies are not
decompiled into statements, and nothing compiles ActionScript. Code a game loads at run time
(a second SWF, often encrypted) is not in the movie and is not reached.

## Results on the Ruffle corpus

Counts are from `flare import` on each file, one process per file, 30 s limit each. The run was
done twice; the table is the second run, after the repair pass and the non-movie check.

| Samples | Imported | Refused |
|---|---|---|
| 5,046 `.swf` | 5,027 | 19 |
| 1,415 `.fla` (1,256 zipped XFL, 159 legacy binary) | 1,415 | 0 |
| 1 `.spl` | 1 | 0 |
| **6,462** | **6,443** | **19** |

Before the repair pass the same run imported 6,335 and refused 127. Of the 127, 110 were the End
record cases above and 17 were other refusals.

The 19 refusals, by reason:

- **Refused correctly (10):** files that Ruffle's suite marks as broken on purpose: a zero-length
  file, a truncated tag past the end of the file, an LZMA length that claims too much or too
  little, two movies whose tag counts ask for memory they should not get, and four files that
  are not Flash at all (a PNG and similar, named `.swf`).
- **Refused, a gap (9):** valid-looking movies Flare does not accept yet:
  - a stage 0 or negative pixels wide or high (5 movies: `goto_rewind_movieclip_replace`,
    `scopes_dont_cache/order-1`, `order-2`, `slot_disp_id_shared_numbering`,
    `tags_after_last_showframe`). Flash Player would still play these. The right fallback is not
    decided, so they stay refused with the reason;
  - a frame rate of 0 or negative (2 movies: `stage_framerate_zero`, `stage_framerate_negative`);
  - `PlaceObject2` with a key-press clip action and no key code
    (`timeline/clip_action_no_key_code`): the `swf` crate rejects it;
  - a sprite that still fails with "unexpected end of file" after the repair pass
    (`visual/static_text_offstage`). Not investigated yet.

## What the import leaves out (counts from the same run)

Counted over the 6,319 corpus movies and FLA files that imported with at least one note. The
note is the importer's own text, so the list is what Flare says about each file, not a claim of
its totals. The counts are from the build before the repair pass; the repair adds one Info note
per movie that needed it.

| Note (summarised) | Files |
|---|---|
| Scripts (ActionScript, AS3 `DoABC`) not imported | 5,134 |
| Frame labels and scenes not imported | 2,846 |
| Frame scripts not imported | 2,047 |
| Source data Flare cannot edit, kept and written back on export | 1,256 |
| Movie clip keeps its type, its clock and scripts not carried out | 968 |
| Text (static, dynamic, input) not imported | about 800 |
| Buttons not imported (type kept) | 174 |
| Pictures and bitmap instances not imported | about 120 |
| Sound not imported | 51 |
| Gradients: first stop taken; radial as the average of the ends | 120 and 38 |
| Masks: the mask left out (27); mask layers skipped (27); blend modes (50); filters (105 instance, 36 other); colour effects (102 not imported, 182 instance effects ignored) | see left |
| Shape morphs not imported | 17 |
| Legacy binary FLA: layer stacks but no artwork or keyframe contents | 159 |

## Known open issue: #117 (Windows crash importing FLA and SWF)

Issue #117 reports a crash about 1% into a small FLA import on Windows 10 and says a Flare
project crashes the same way. Desktop opens and imports now go through `IoJob::Open` and
`IoJob::Import` on the runtime's I/O worker; the UI polls their results. The project-file crash
does not pass through the Flash reader, and this report has not been reproduced on Windows, so
the cause remains unknown. The next useful evidence is a current build's Windows crash dump and
the affected files (or a minimal reproducer).

## Issue #47 (BFDI `.fla`)

Not checked: no BFDI file is in this environment, and the reference samples do not include one.
The legacy reader only recovers stage, library and some layer metadata, so a BFDI file would not
show its artwork or keyframe contents. A `.zip` wrapper with exactly one nested `.fla` is accepted;
the inner file is imported and the wrapper is not kept as the editable source.

## Reference sources

- [fla-decoder](https://github.com/eddiemoore/fla-decoder) (MIT): its `docs/FORMAT.md` is the
  binary FLA notes. Format facts inform the bounded Flare reader; no decoder code is ported.
- [fla-viewer](https://github.com/lifeart/fla-viewer) (ISC per `package.json`, no licence file):
  facts only. Its `src/__tests__/fixtures` has six FLA files. `btnstrob.fla` is a real MX 2004
  file, according to its `docs/binary-fla-fixes.md`. The others are generated by its `scripts/`
  (`gen-binary-fla-*.mjs`). They are used locally and not committed. Their document-settings
  streams do not match the layouts in `legacy/layout.rs`, so they are refused (binary-layers,
  binary-mx2004, binary-timeline, binary-v4, binary-difat). `easing-tokens.fla` is a ZIP and
  imports.
- Ruffle's `swf` crate (MIT OR Apache-2.0): the SWF parser, a dependency.
- Not fetched in this session: JPEXS (GPLv3, facts only if ever), openfl, flash-fla-extractor and
  the other parsers a web search would find. No leaked Adobe specification was used.

## Next steps, in order

1. Legacy binary FLA: read keyframe contents and drawings of the MX and CS4 layout, starting with
   `btnstrob.fla`, which is the one real file. Add more real files before writing more code.
2. The stage and frame-rate gaps above: decide the fallback with the maintainer, then test it.
3. Desktop load on a worker thread for #117.
4. SOL, `.as`, `.spa`: each needs its own reader and a sample set first. (SWC, SWF templates, FLP and the Adobe MP4 profiles closed on 2026-11-13.)

## Real files found on the web (2026-11-06)

The XFL projects were found by hand and fetched from raw public URLs. Licences are as stated in each
project's LICENSE file (the header was read); each sample is read in place and never committed.

| Source | Licence (checked) | Files | `flare import` result |
|---|---|---|---|
| Ruffle test corpus (`third_party/ruffle`) | see `docs/BACKLOG.md` | 6,462: 5,046 SWF, 1,415 FLA, 1 SPL | 6,443 ok, 19 refused (as above). All 1,416 FLA/SPL import |
| Flashbang (`cure53/Flashbang`, `shumway/` examples and tests) | MPL-2.0 (`LICENSE`) | 77 FLA (zipped CS-era files), 160 SWF, 6 XFL folders | 77 FLA ok, 159 SWF ok, 1 refused (`shumway/examples/clipping/mask.swf`: frame rate "-125" out of range), 6 XFL ok |
| OStimNG `flash/OstimBar` (`VersuchDrei/OStimNG`) | GNU GPL (LICENSE header) | 1 XFL project (`DOMDocument.xml` and 1 library file) | ok after the `/` fix. Before it, 2 edges were skipped with "bad number" |
| CrazyFlashNight `scripts/WarlordDogHost` (`FlashNightModReborn/CrazyFlashNight`) | GNU GPL (LICENSE header) | 1 partial XFL project | ok. One instance refers to a symbol in a library file this project does not include ("missing symbol", accurate) |

GPL samples are test inputs only; nothing from them is committed.

What the real files exposed, and what was fixed:

- **Animate's lossless bitmap payload (`bin/M *.dat`)**, worked out from real files (no licensed
  code used). Little-endian throughout: `03 05`; row length in bytes, width, height (u16 each);
  frame in twips, left, right, top, bottom (i32 each, 20 twips a pixel); at offset 24 a has-alpha
  byte, at 25 a compressed byte; the data from offset 26. Compressed, the data is one zlib stream
  (`78 01` header and Adler-32 included) cut into chunks that each start with their u16 length,
  ended by a chunk of length 0; inflated it is exactly `row length * height` bytes. Pixels are
  premultiplied **ARGB** bytes (alpha first); with the alpha byte 0 the pixels are opaque. Checked
  on 67 `.dat` payloads from the Flashbang FLAs: all 53 with the signature are 32-bit rows and
  inflate to exactly the header size (49 with alpha, 4 without), and several decode to sensible
  pictures (a photo, a Firefox logo with soft shadow, button skins). The rest are not bitmaps in
  this format (empty files, JPEG, headerless audio). Not verified: an uncompressed payload (the
  compressed byte 0) was never seen, and is read as raw rows after offset 26; a payload whose
  row length is not 4 * width (presumably 8-bit palette) was never seen and is reported as not
  imported.

- **Bitmap pixels live in `bin/`**: Animate writes `bitmapDataHRef="M 1 ....dat"`, with the file
  at `bin/M 1 ....dat`, not `LIBRARY/<href>`. Those reported "image file not found" (47 items).
  Now read from `bin/`; PNG, JPEG and Animate's own payload (below) decode.
- **Edges with `/` as a line**: `!209 -235/-33 -1` (OStimNG) was a bad number. `/` is a line now.
- **Motion object tweens** (sampled per frame since 2026-11-07, see below): `tweenType="motion object"` on instances was imported as a linear
  tween (the curves were reported as not imported; one real file has them, see below).

Still missing, from the same files:

- **Frame scripts** (178 FLAs carry them), **movie clip clocks**, **frame labels**, **text**
  (`DOMStaticText`, `DOMDynamicText`), **radial and multi-stop gradients**, **filters**, **blend
  modes**, **sound**. Instance colour effects (10 FLAs in that run) have been imported since
  2026-11-30, and a SWF's colour transforms with them.

## Motion object curves (2026-11-07)

Read from the `AnimationCore` of a `motionObjectXML` (CS4 and later). Behaviour was checked
against the file layout described in the reference listed under "Reference sources"; the code
is Flare's own. What is done:

- Each frame of the tween becomes one keyframe, at the matrix the curves give there. The value
  of a channel at frame `n` is `n * TimeScale / frame rate` ticks into its keys, so the
  file's own Bezier handles (in ticks) shape the motion; a key with no handle is a straight line.
- Channels: `Motion_X` and `Motion_Y` (offsets, in pixels), `Rotation_Z` (degrees), `Skew_X`
  (degrees, leaning the second axis), `Scale_X` and `Scale_Y` (percent). Each is relative to its
  value at the first tick, so frame 0 is the instance as it was placed.
- Not imported, each named in the diagnostics: a non-zero time map (the keys keep their own
  timing); `Skew_Y`; colour curves (`Colors`: instances have colour effects now, but the curves are not yet read into keyframes of them); filter
  curves. A key with a value that is not a number is skipped; two keys at the same time make the
  curve unreadable and it is reported.
- A tween over 4096 frames stays linear and says so. The `motionObjectXML` is kept as source
  data, so an export still carries it beside the sampled frames.

- A whole-curve time map (`<TimeMap type strength>`, the Motion Editor's ease) of the Quadratic,
  Cubic, Quartic or Quintic family is applied to the motion's timing. Its direction and blend
  follow the sign and value of the strength (checked against no Animate playback). Other types
  are reported and the curves keep their own timing.
- The rotation and scale turn about the instance's `transformationPoint`, and the offsets move
  that point; with no transformation point the origin is used.

Checked by `tests/xfl_motion.rs` (12 tests, failure paths included). The one real motion object
found is `web/flashbang/shumway/examples/audio/sound2.fla` (Flashbang, MPL-2.0, read in place):
its tween has `Motion_X`, `Motion_Y` and `Rotation_Z` keys in ticks (TimeScale 24000, 79 frames),
a `Quadratic` time map of strength 10 on each property, and a transformation point of (51.7, 51.7).
That file is a zip with a damaged central directory, which Flare reads through its own path;
the `Skew_Y` curve is reported as not imported. No other sample has a motion object.

## Import before and after (2026-11-07)

`flare import` on 83 sample files: the Flashbang `.fla` and `.xfl` files, the OStimNG and
CrazyFlashNight projects, and the Ruffle corpus's `.fla` files under `third_party/ruffle` (read in
place; the list and counts are in the run log of this session). Before: the build without the
motion code. After: the build with it. Each file's diagnostics were counted by the importer's own
note text.

- 82 files give the same diagnostics as before.
- `sound2.fla` changes: "motion object curves are not imported" is replaced by the sampled tween
  (79 frames, one keyframe each), and the diagnostics name the curves that are still not
  imported (`Skew_Y`). Its other notes are unchanged.
- Refusals: none before or after.

## Shape hints, layer depth and the camera in XFL (2026-12-25)

Read and written by `flare-import` `xfl/hints.rs`, `xfl/depth.rs`, `xfl/camera.rs` and `flare-export`
`writer/hints.rs`, `writer/depth.rs`, `writer/camera.rs`. Round trips: `flare-export/tests/xfl_hints.rs`
and `xfl_camera_depth.rs`. Importer fixtures: `flare-import/tests/xfl_hints_depth_camera.rs`.

Every element and attribute below has one status. "Confirmed" means a real XFL file was read in this
session that contains it; the file is named. "Reader-reported" means an open-source reader or writer
names it, but no real file with it was available here. "Inferred" means Flare's own decision.
Nothing is called confirmed on a reader's word.

### Sources

- **eliasku/animate-tests** `assets/camera_layer/DOMDocument.xml`: public domain (Unlicense), saved by
  Animate 20 on macOS. The one file with the camera layer and the native depth/attachment flags.
- **runouw/Super-Mario-63** `LIBRARY/LDP Transitio.xml` and `LIBRARY/Effects/Transitions/transition to
  down.xml`: real Animate-saved shape tweens (`tweenType="shape"`). No hints in them.
- **FlashNightModReborn/CrazyFlashNight** `tools/cf6-manman-assets/r8-baked/Symbol 1118.xml`: a real
  XFL timeline with `layerDepthEnabled="true"`. No depth values in it.
- **lifeart/fla-viewer** (`src/fla-parser.ts`, `src/native-camera.ts`, its test and `AGENTS.md`): a
  reader for Animate's native camera and depth, checked by its author against the HTML5 output of
  real files. Its licence was not checked here.
- **AniCraft** (`crates/xfl/src/morph_hints.rs`, ADR 0023): a reader of the hint list, from files its
  author observed. Apache-2.0 or MIT. Not a file we hold.
- **JPEXS** (`jindrapetrik/jpexs-decompiler`, `MorphShapeTween.java`): a writer of the hint list.
  GPL. Read for layout only.
- **Legacy Flare** `original/flare/sources/flash/shapetween.cpp` and `original/flare/sources/flarelib/
  flashpreflight.cpp`: the old Flare reader of morph hints, and its preflight that names `frameZDepth`.
  Read only.

Nothing was copied from any of them, and no file in this repository refers to another project's files.

### Status of each element and attribute

| Element or attribute | Status | Source |
|---|---|---|
| `DOMTimeline` `cameraLayerEnabled="true"` | Confirmed | eliasku sample |
| `DOMTimeline` `layerDepthEnabled="true"` | Confirmed | eliasku sample; CrazyFlashNight `Symbol 1118.xml` |
| `DOMLayer` `layerType="camera"` | Confirmed | eliasku sample |
| `DOMLayer` `attachedToCamera="true"` on a normal layer | Confirmed | eliasku sample (`Layer_3`, `camera_overlay`) |
| `DOMLayer` `attachedToCamera="true"` on a folder | Confirmed | eliasku sample (`folder2`) |
| Camera instance: `DOMSymbolInstance` `libraryItemName="__Camera__"` `name="___camera___instance"` `isVisible="false"` | Confirmed | eliasku sample |
| Camera instance `matrix/Matrix` with `a`, `d`, `tx`, `ty`; `transformationPoint/Point` | Confirmed | eliasku sample; CrazyFlashNight `Symbol 1118.xml` (35 `Matrix` elements, all with `a`, `d`, `tx`) |
| `__Camera__` is not in the library | Confirmed for that sample | eliasku sample (its only symbol is an `Include` of another file) |
| Camera keyframes with `tweenType="motion"` | Reader-reported | fla-viewer `AGENTS.md`: "Camera keyframes tween like any classic tween". The sample has no camera tween |
| Camera zoom = 1 / scale of the matrix; centre = `tx`, `ty`; turn = `atan2(b, a)` | Reader-reported | fla-viewer `native-camera.ts` and its note "camera scale 0.5 is 200% zoom". Not compared with Animate's picture |
| `DOMFrame` `frameZDepth` (the name; value per keyframe; absent means 0) | Reader-reported | fla-viewer (parser and its test); legacy `flashpreflight.cpp` reads a `frameZDepth` frame property. No Animate file with it was available |
| Negative `frameZDepth` is nearer the camera | Reader-reported | fla-viewer `native-camera.ts` |
| A motion tween moves `frameZDepth` linearly to the next keyframe's; other keyframes hold it | Reader-reported | fla-viewer `layerZDepthAt` |
| Animate's runtime focal length of 528.25 | Reader-reported | fla-viewer. Flare keeps its own focal length of 1000, so the same depth gives different parallax |
| `DOMFrame` child `MorphShape` on a shape tween, with `morphSegments` then `morphHintsList`, before `elements` | Confirmed | Super-Mario-63 files (the `morphSegments` there are non-empty; in one file it is empty). Flare reads the hints from it; its morph cache is not kept, and the export writes `morphSegments` empty |
| `morphHintsList` inside `MorphShape`, after `morphSegments` | Confirmed (layout) | Super-Mario-63 files, where the list is empty. The layout is the one Flare writes; a non-empty list is reader-reported (below) |
| A non-empty `morphHintsList` inside `MorphShape` | Reader-reported | AniCraft ADR 0023 (its note: the list is on the keyframe that starts the tween); JPEXS writer, which writes it on the frame. No file here has a non-empty one |
| Writing an empty `morphSegments` next to the hints, and Animate accepting it | Inferred | The empty `morphSegments` in one Super-Mario-63 file. Animate's acceptance of a hand-written cache is not checked |
| `MorphHint` with `startPoint`, `endPoint`, `key` | Reader-reported | AniCraft `morph_hints.rs`; JPEXS writer. No file here has a `MorphHint` |
| Point text `"x, y"`, each `#WHOLE.FRACTION` hex of signed 24.8 twips (`#FFFFFB.FB` is -1029 twips); decimal in units of 256 twips | Reader-reported | AniCraft tests; JPEXS `coordinate()`; legacy Flare `shapetween.cpp` |
| `MorphHint` `key` is `0` | Reader-reported, with a conflict | AniCraft says 0 in every Animate file it saw. JPEXS writes the letter index. Flare writes 0 and does not read it |
| At most 26 hints (`a` to `z`) | Inferred | Animate's letters, and AniCraft's `MAX_SHAPE_HINTS`. Not stated in any file |

### Inferred (Flare's own decisions, no file to check)

- **Depth between keyframes.** A reader's rule, taken as the behaviour: a motion tween is a line to the
  next keyframe, and a held keyframe keeps its value. Flare's keys reproduce it: a motion tween is a
  line between two keys, and a held keyframe gets a key on its last frame.
- **Switches.** `layerDepthEnabled="false"`: depths are not applied, and that is reported as
  information. `cameraLayerEnabled="false"`: the camera is not imported and its layer is kept as source
  data. An attached layer's flag is read whatever the switches say.
- **Malformed hints.** One malformed point drops the whole list, because a letter is a position and a
  gap would move the later ones. The drop is reported. A list on a frame that is not a shape tween is
  reported and not read.
- **Defaults in `Matrix`.** A missing `a` or `d` reads as 1 and a missing `b`, `c`, `tx` or `ty` as 0.
  This is the Flash convention. The sample writes `a`, `d`, `tx`, `ty` explicitly and leaves `b` and
  `c` out when zero, so the defaults are not exercised by a file.
- **Precision.** Points are written in whole twips (1/20 px).
- **Camera skew.** A matrix with unequal scale or a skew is read with its overall zoom and turn, with a
  warning. Export writes a uniform scale only.

### Not written, and what the export says

- A depth change between the keys of one motion tween, or inside a keyframe that is not tweened, cannot
  be written (Animate has one depth per keyframe). The export warns at that keyframe.
- Depth on a camera, folder, guide or mask is not written.
- Depth inside a symbol is not applied in Flare; the export writes it the same way as on the stage.
- The camera's colour effect is not in the model and is not written.
- Animate's morph cache (`morphSegments`) is not written; the export writes it empty, and Animate rebuilds it from the tween (inferred, see the table).

### What would settle the open items

A Flash file saved by Animate that has (a) a shape tween with a non-empty `morphHintsList` in its `MorphShape`
and `MorphHint` points, and (b) a layer with a `frameZDepth` other than 0 on a motion-tweened keyframe.
Until one is in hand, those rows stay "reader-reported".

### Checked on a real file

`flare import` of the eliasku camera sample (run in this session) gives a layer of kind `camera` on the
scene, and its keyframe's zoom and place come from the matrix. The file's other notes are the ones it
causes itself: a missing `Include` and layers parented to a layer rather than a folder.
