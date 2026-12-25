//! Getting the stage onto a texture.

use egui::{Pos2, Rect};
use flare_runtime::RenderJob;

use super::*;

impl Workspace {
    /// Whether artwork off the stage is drawn: with the pasteboard shown, and not while looking
    /// through the camera, which sees only its frame.
    pub(super) fn pasteboard_shown(&self) -> bool {
        self.display.show_pasteboard && !self.camera_preview
    }

    /// The layer onion skin's ghosts are drawn of: the one being drawn on, so the frames around
    /// it are not lost among every other layer's. Edit Multiple Frames shows every layer, since
    /// any of them can be edited there; frames edited because they are selected show only their
    /// own layer, the only one edited.
    pub(super) fn ghost_layer(&self, onion: OnionSkin) -> Option<flare_core::LayerId> {
        if onion.multi.is_some() {
            self.multi_frame_layer()
        } else if onion.enabled {
            self.active_layer_id()
        } else {
            None
        }
    }

    /// The part of the stage, and of the pasteboard when it shows, that may be drawn, in the
    /// units of what is being edited (a symbol edited in place has its own).
    fn drawable_bounds(&self) -> Rect {
        let extent = self.stage_extent();
        self.content_region(if self.pasteboard_shown() {
            flare_ui::view::pasteboard(extent)
        } else {
            Rect::from_min_size(Pos2::ZERO, extent)
        })
    }

    /// What is on screen, in the units of what is being edited, with the density it is shown
    /// at: what the texture must hold for the stage to look right.
    fn visible_stage_view(&self, pixels_per_point: f32) -> Option<(Rect, f32)> {
        let (region, density) = self.visible_stage_region(pixels_per_point)?;
        Some((self.content_region(region), self.content_scale(density)))
    }

    /// The part of the stage, and of the pasteboard when it shows, that is on screen, with the
    /// density it is shown at, in stage units.
    fn visible_stage_region(&self, pixels_per_point: f32) -> Option<(Rect, f32)> {
        let extent = self.stage_extent();
        let visible = if self.pasteboard_shown() {
            self.stage_view.visible_pasteboard(self.stage_panel, extent)
        } else {
            self.stage_view.visible_region(self.stage_panel, extent)
        };
        match visible {
            Some(region) => {
                let scale = self.stage_view.scale(self.stage_panel, extent);
                Some((region, (scale * pixels_per_point).max(f32::EPSILON)))
            }
            None if self.stage_panel == Rect::NOTHING => {
                Some((Rect::from_min_size(Pos2::ZERO, extent), 1.0))
            }
            None => None,
        }
    }

    /// The part of the stage, and of the pasteboard when it shows, to render and at what size:
    /// what is on screen plus a margin, at the resolution it is shown, as of the last layout.
    /// Before any layout it is the whole stage.
    pub(super) fn desired_texture_view(
        &self,
        pixels_per_point: f32,
        max_side: u32,
    ) -> Option<TextureView> {
        let (visible, density) = self.visible_stage_view(pixels_per_point)?;
        // The margin is a few screen points of picture beyond the panel, so a short pan still
        // has artwork under it rather than asking for a frame it could show again.
        let margin = STAGE_TEXTURE_MARGIN / density;
        let bounds = self.drawable_bounds();
        let region = visible.expand(margin).intersect(bounds);
        let side = |length: f32| ((length * density).ceil() as u32).clamp(1, max_side.max(1));
        Some(TextureView {
            region,
            size: [side(region.width()), side(region.height())],
        })
    }

    /// Keeps the stage texture matching what should be on screen. A picture that is already
    /// cached is shown at once; otherwise the frame is drawn on the render worker and the
    /// previous picture stays up (drawn where it belongs) until the new one arrives.
    pub(super) fn ensure_stage_texture(&mut self, ctx: &egui::Context) {
        // The camera can go (undo, removal) while it is being looked through.
        if self.camera_preview && !self.has_camera() {
            self.set_camera_preview(false);
        }
        self.install_rendered(ctx);
        let key = (self.context_serial, self.active().revision(), self.frame);
        // While a move or transform is held the stage shows where it would leave the selection.
        let preview = self.previewed_document();
        let preview_stamp = preview.as_ref().map(|(stamp, _)| *stamp);
        let onion = self.effective_onion();
        let ghost_layer = self.ghost_layer(onion);
        let text_epoch = self.text_epoch();
        let look = self.stage_look();
        let Some((wanted, density)) = self.visible_stage_view(ctx.pixels_per_point()) else {
            // Nothing of the stage is on screen: keep the last texture, there is nothing to draw.
            return;
        };
        // A picture that already holds what is on screen is kept, even if it reaches further.
        // Panning a little then costs nothing, and a slow pan asks for one picture per margin.
        // It must also lie within what may show: hiding the pasteboard must not keep a picture
        // with off-stage artwork in it. The same view is kept whatever its density, since at the
        // largest texture there is none sharper to draw.
        let allowed = self.drawable_bounds();
        let Some(view) = self.desired_texture_view(ctx.pixels_per_point(), texture_side_limit(ctx))
        else {
            return;
        };
        let usable = |held: &TextureView| {
            held == &view || (allowed.contains_rect(held.region) && covers(held, wanted, density))
        };
        if self.texture.as_ref().is_some_and(|t| {
            t.key == key
                && t.onion == onion
                && t.ghost_layer == ghost_layer
                && usable(&t.view)
                && t.text_epoch == text_epoch
                && t.preview == preview_stamp
                && t.look == look
        }) {
            return;
        }
        if self.pending_render.as_ref().is_some_and(|p| {
            p.key == key
                && p.onion == onion
                && p.ghost_layer == ghost_layer
                // Panning can produce a new viewport on every pass. Let the worker finish
                // this picture, then ask for the newest viewport, or every result can be stale.
                && p.text_epoch == text_epoch
                && p.preview == preview_stamp
                && p.look == look
        }) {
            return; // already being drawn
        }
        // One held-drag picture at a time. The worker draws only the newest request, so if every
        // pointer move asked for another, a drag faster than a frame takes to draw would drop
        // every picture as out of date and the artwork would not move until the button came up.
        // The finished picture wakes the window, which then asks for wherever the drag is by then.
        if preview_stamp.is_some()
            && self
                .pending_render
                .as_ref()
                .is_some_and(|p| p.key.0 == key.0 && p.preview.is_some())
        {
            return;
        }
        let Some(scene) = self.document().scenes().first().map(|s| s.id()) else {
            self.texture = None;
            return;
        };
        let ghost_frames = if onion.multi.is_some() {
            // Every keyframe in the range at full strength, under the playhead's frame.
            self.multi_frames_shown()
                .into_iter()
                .filter(|f| *f != self.frame)
                .map(|f| (f, 1.0))
                .collect()
        } else if onion.enabled {
            onion_ghosts(self.frame, self.scene_frames(), onion.before, onion.after)
        } else {
            Vec::new()
        };
        let context = key.0;
        let snapshot = preview.map_or_else(|| self.active().snapshot(), |(_, document)| document);
        let snapshot = self.stage_document(snapshot);
        // What the frame draws, to see whether the same picture is already around. Evaluating a
        // frame is cheap next to drawing it.
        let signature = {
            use std::hash::{Hash, Hasher};
            let document: &flare_document::Document = &snapshot;
            let evaluate = |frame: u32| {
                if self.camera_preview {
                    flare_eval::evaluate_frame(document, scene, frame)
                } else {
                    flare_eval::evaluate_frame_without_camera(document, scene, frame)
                }
            };
            // The ghosts are of one layer when onion skin shows only the layer drawn on.
            let evaluate_ghost = |frame: u32| match ghost_layer {
                None => evaluate(frame),
                Some(layer) if self.camera_preview => {
                    flare_eval::evaluate_frame_of_layer(document, scene, frame, layer)
                }
                Some(layer) => flare_eval::evaluate_frame_of_layer_without_camera(
                    document, scene, frame, layer,
                ),
            };
            let current = match evaluate(self.frame) {
                Ok(frame) => frame,
                Err(e) => {
                    self.report(format!("Cannot render frame: {e}"));
                    return;
                }
            };
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            current.signature().hash(&mut hasher);
            // Outlines and faded pictures of the same frames are different images, and so is
            // the view through the camera.
            self.camera_preview.hash(&mut hasher);
            text_epoch.hash(&mut hasher);
            onion.ghost_outlines().hash(&mut hasher);
            // Tinted ghosts, and ghosts of other colors, are other pictures.
            onion.tints().hash(&mut hasher);
            self.display.outline_mode.hash(&mut hasher);
            self.outlined_sheets().hash(&mut hasher);
            for (frame, opacity) in &ghost_frames {
                if let Ok(ghost) = evaluate_ghost(*frame) {
                    ghost.signature().hash(&mut hasher);
                    opacity.to_bits().hash(&mut hasher);
                }
            }
            hasher.finish()
        };
        let hit = self.frame_cache.iter().rposition(|c| {
            c.context == context
                && std::sync::Arc::ptr_eq(&c.document, &snapshot)
                && c.signature == signature
                && (c.view == view
                    || (allowed.contains_rect(c.view.region) && covers(&c.view, wanted, density)))
        });
        if let Some(index) = hit {
            // Most recently used goes last.
            let entry = self.frame_cache.remove(index);
            let handle = entry.handle.clone();
            let cached_view = entry.view;
            self.frame_cache.push(entry);
            self.pending_render = None;
            self.texture = Some(StageTexture {
                handle,
                view: cached_view,
                key,
                onion,
                ghost_layer,
                text_epoch,
                preview: preview_stamp,
                look,
            });
            return;
        }
        let id = self.background.next_id();
        self.pending_render = Some(PendingRender {
            id,
            key,
            document: std::sync::Arc::clone(&snapshot),
            onion,
            ghost_layer,
            view,
            signature,
            text_epoch,
            preview: preview_stamp,
            look,
        });
        self.background.submit_render(RenderJob {
            id,
            document: snapshot,
            scene,
            frame: self.frame,
            outlines: onion.ghost_outlines(),
            tints: onion.tints(),
            outline_mode: self.display.outline_mode,
            outline_layers: self.outlined_sheets(),
            through_camera: self.camera_preview,
            ghosts: ghost_frames,
            ghost_layer,
            viewport: flare_render::Viewport {
                x: f64::from(view.region.min.x),
                y: f64::from(view.region.min.y),
                width: f64::from(view.region.width()),
                height: f64::from(view.region.height()),
            },
            size: view.size,
            // Drawn over nothing: the stage color is painted under the picture on the stage only,
            // so artwork off the stage lies on the pasteboard.
            background: flare_core::Rgba8::TRANSPARENT,
            text_preview: self.text_preview_render(),
        });
        // Inline, the picture is ready already; with workers it arrives on a later pass.
        self.settle_inline();
        self.install_rendered(ctx);
    }

    /// Turns finished drawings into textures. Only the frame asked for most recently is kept:
    /// anything else was overtaken while it was being drawn.
    pub(super) fn install_rendered(&mut self, ctx: &egui::Context) {
        for (id, result) in std::mem::take(&mut self.render_inbox) {
            let Some(pending) = self.pending_render.take_if(|p| p.id == id) else {
                continue;
            };
            let color = match result {
                Ok(color) => color,
                Err(message) => {
                    self.report(format!("Cannot render frame: {message}"));
                    continue;
                }
            };
            self.frames_rendered += 1;
            let handle = ctx.load_texture("stage", color, egui::TextureOptions::LINEAR);
            let context = pending.key.0;
            // Pictures of other tabs can never be shown again; those of earlier states of this
            // one can, by undo, so they stay until the cache's limits push them out.
            self.frame_cache.retain(|c| c.context == context);
            // A picture of a held drag is never shown again once the pointer moves on; caching
            // it would only push out pictures that undo can bring back.
            if pending.preview.is_none() {
                self.frame_cache.push(CachedFrame {
                    context,
                    document: pending.document,
                    signature: pending.signature,
                    view: pending.view,
                    handle: handle.clone(),
                });
                self.trim_frame_cache();
            }
            self.texture = Some(StageTexture {
                handle,
                view: pending.view,
                key: pending.key,
                onion: pending.onion,
                ghost_layer: pending.ghost_layer,
                text_epoch: pending.text_epoch,
                preview: pending.preview,
                look: pending.look,
            });
        }
    }

    /// Drops the least recently used frames until the cache fits its limits. The newest frame
    /// is always kept, so a single large frame is still shown.
    pub(super) fn trim_frame_cache(&mut self) {
        while self.frame_cache.len() > 1
            && (self.frame_cache.len() > FRAME_CACHE_ENTRIES
                || self
                    .frame_cache
                    .iter()
                    .map(CachedFrame::bytes)
                    .sum::<usize>()
                    > FRAME_CACHE_BYTES)
        {
            self.frame_cache.remove(0);
        }
    }
}

/// During a pan the last texture can be missing the strip just uncovered. Reuse those
/// pixels from earlier views of this exact drawing. Each pixel must be painted only once
/// even where views overlap, because a layer may be translucent.
impl Workspace {
    pub(super) fn paint_exposed(
        &self,
        painter: &egui::Painter,
        texture: &StageTexture,
        wanted: Rect,
        origin: Pos2,
        scale: f32,
    ) {
        let Some(current) = self
            .frame_cache
            .iter()
            .find(|c| c.handle.id() == texture.handle.id())
        else {
            return;
        };
        let mut missing = outside(wanted, texture.view.region);
        for old in self
            .frame_cache
            .iter()
            .rev()
            .filter(|old| {
                old.signature == current.signature
                    && old.context == current.context
                    && std::sync::Arc::ptr_eq(&old.document, &current.document)
                    && old.handle.id() != current.handle.id()
            })
            .take(6)
        {
            if missing.is_empty() || missing.len() > 32 {
                break;
            }
            let region = old.view.region;
            let uv = |p: Pos2| ((p - region.min) / region.size()).to_pos2();
            let screen = |p: Pos2| origin + p.to_vec2() * scale;
            let mut next = Vec::new();
            for hole in missing {
                let patch = hole.intersect(region);
                if patch.is_positive() {
                    painter.image(
                        old.handle.id(),
                        Rect::from_min_max(screen(patch.min), screen(patch.max)),
                        Rect::from_min_max(uv(patch.min), uv(patch.max)),
                        egui::Color32::WHITE,
                    );
                }
                next.extend(outside(hole, region));
            }
            missing = next;
        }
    }
}

pub(super) fn outside(area: Rect, covered: Rect) -> Vec<Rect> {
    let cut = area.intersect(covered);
    if !cut.is_positive() {
        return vec![area];
    }
    let mut result = Vec::with_capacity(4);
    for (x, y) in [
        (area.x_range(), (area.top()..=cut.top()).into()),
        (area.x_range(), (cut.bottom()..=area.bottom()).into()),
        ((area.left()..=cut.left()).into(), cut.y_range()),
        ((cut.right()..=area.right()).into(), cut.y_range()),
    ] {
        let strip = Rect::from_x_y_ranges(x, y);
        if strip.is_positive() {
            result.push(strip);
        }
    }
    result
}

/// Whether `view` holds all of `region`, at least as sharply as `density` pixels a stage unit.
/// The half-pixel slack is for the rounding a texture's size goes through.
fn covers(view: &TextureView, region: Rect, density: f32) -> bool {
    let half = 0.5 / density.max(f32::EPSILON);
    let held = view.region;
    let held_density = view.size[0] as f32 / held.width().max(f32::EPSILON);
    held.min.x <= region.min.x + half
        && held.min.y <= region.min.y + half
        && held.max.x >= region.max.x - half
        && held.max.y >= region.max.y - half
        && held_density + 0.001 >= density
}
