# Layer depth: the camera's parallax, depth over time and attaching layers

Animate's Layer Depth panel puts each layer of a scene at a depth behind the stage, so the camera's
pans and zooms move a deeper layer less: a background drifts while the foreground walks past it.
This records what Flare builds, and where it departs from AniCraft.

## Provenance

The design follows AniCraft's ADR 0082 (camera depth, attaching layers and colour), its
`crates/doc/src/camera.rs` (the depth view and the depth keys) and its `src/layer_depth.rs` (the
panel's track). The pinhole formula, the depth range and the focal length are AniCraft's, and so are
the rules: the camera at rest draws every layer as drawn, depth 0 is the stage view exactly, a key
tweens linearly and holds outside its keys, and the first key away from frame 0 also keys frame 0 with
the depth it had. The Flare code is written for Flare's document model. See the attribution in
[ATTRIBUTION.md](../../ATTRIBUTION.md).

## The model

- A layer has `depth` (pixels behind the stage; negative is in front), `depth_keys` (sorted by frame, one
  per frame, at most 4 096) and `attached` (see `crates/foundation/flare-document/src/depth.rs` and
  `timeline/depth.rs`). Depth is kept in `-500` to `10 000` pixels; a non-finite depth reads as 0.
- Depth keys live on the layer by frame number, not on its keyframes. Depth is a property of the layer's
  place in the scene: it must tween across keyframe boundaries, and cutting or pasting artwork must not
  lose it. Inserting or removing frames moves the keys after them, as sound cues move
  (`flare-editor` `frames/depth_keys.rs`).
- The storage file writes the three fields only when they differ from the defaults (a layer at the stage
  plane writes nothing), so a file from before depth opens unchanged and no schema version is bumped.

## The picture

- `Camera::view_at_depth(stage, depth)`: with `d = FOCAL / zoom + depth`, a stage point `p` lands at
  `mid + R(-rotation) · ((FOCAL + depth) / d · (p - mid) - FOCAL / d · (centre - mid))`, where
  `FOCAL` is 1 000 pixels. A pan by `Δ` at zoom 1 moves the layer by `Δ · parallax(depth)`, with
  `parallax(depth) = FOCAL / (FOCAL + depth)`. A layer the camera has reached (`d` under 10 pixels) is not
  drawn.
- An attached layer's view is the identity: through the camera it stays where it is drawn on screen.
  While editing, every layer is drawn in stage space, as it was drawn.
- `flare-eval` gives each scene layer its own view (`Lens::layer_view`); symbols inside a layer share it,
  and depth inside a symbol is not applied. The publishers use `Level::view_of(layer)`.
- Layers are drawn deepest first (`flare_eval::draw_order`): ties keep the timeline order, so a scene with
  no depth draws as before. Editing, every export and the SWF and HTML5 publishers use the same order. The
  SWF publisher numbers depths per frame in that order when a layer has depth.

## Editing

- `flare_commands::layers::{set_depth, key_depth, remove_depth_key, clear_depth_keys, set_attached}`
  return command batches (`LayerChange::Depth`, `DepthKeys`, `Attached`), so every edit is one undo step and a
  failed batch changes nothing. Cameras, folders, guides and masks take no depth. Setting a plain depth on
  a layer with keys is refused: keys decide the depth at each frame.
- Bounds: at most 4 096 keys per layer, a key list is sorted and refuses two keys on one frame.

## Surfaces

- Desktop and browser: Window > Layer Depth, a panel docked beside the others (and in the strip by
  default). A row per layer, nearest first: Attach, the key diamond on the frame shown, the depth as a
  number, and a track from the nearest depth to the farthest, laid out by parallax. A value dragged or
  typed is held and applied once when let go.
- Command line: `flare layer depth`, `remove-depth-key`, `clear-depth-keys`, `attach`, `detach`; `flare info`
  lists each layer's `depth`, `depth_keys` and `attached`.
- MCP: `set_layer_depth`; `get_info` lists the same fields.
- `.anicraft` import: a layer's depth, its keys and its attachment; a camera layer's keyframes become camera
  keyframes (the element's translation is the centre, the length of its x axis the zoom, its angle the
  rotation). See [ANICRAFT.md](../ANICRAFT.md).
- XFL: the camera layer is `layerType="camera"`, depth is `frameZDepth` on each keyframe and attachment is
  `attachedToCamera`; the layouts and what is unconfirmed are in [FLASH-FORMATS.md](../FLASH-FORMATS.md).

## Not yet

- Depth inside symbols; easing on depth keys; a Properties row for the depth.
- A keyboard shortcut for the panel's key diamond.
