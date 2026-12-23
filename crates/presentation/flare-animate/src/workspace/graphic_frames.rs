//! The Frame Picker, as Animate's: a window of small pictures of the frames inside the selected
//! Graphic, keyframes only or every frame, at a size the person chooses. A click on one makes it
//! the first frame the instance shows (one undo step, as the Looping section's First does).

use std::collections::HashMap;

use egui::{Rect, Ui};
use flare_core::SymbolId;
use flare_document::{Playback, Timeline};

use super::*;

/// The most frames shown, so a very long symbol does not hold up the window.
const MAX_SHOWN: usize = 300;
/// How many pictures are drawn in one frame of the window; the rest follow in the next ones.
const DRAWN_AT_ONCE: usize = 6;
/// The sizes a picture can be, in points, and the one it starts at.
const SMALLEST: f32 = 40.0;
const LARGEST: f32 = 240.0;
const FIRST_SIZE: f32 = 80.0;

/// The window's settings and the pictures it has drawn.
pub(super) struct GraphicFrames {
    pub(super) open: bool,
    /// Only the frames a layer of the symbol has a keyframe on.
    pub(super) keys_only: bool,
    pub(super) size: f32,
    /// The pictures drawn, by frame, for the symbol, the project revision and the size in
    /// `drawn_for`, with the area of the symbol they all show.
    pub(super) pictures: HashMap<u32, egui::TextureHandle>,
    drawn_for: Option<(SymbolId, u64, u32)>,
    view: Option<Rect>,
}

impl Default for GraphicFrames {
    fn default() -> Self {
        Self {
            open: false,
            keys_only: true,
            size: FIRST_SIZE,
            pictures: HashMap::new(),
            drawn_for: None,
            view: None,
        }
    }
}

/// The frames of `timeline` the picker offers, from 0: those a layer has a keyframe on, or all.
pub(super) fn offered_frames(timeline: &Timeline, keys_only: bool) -> Vec<u32> {
    let count = u32::try_from(timeline.frame_count())
        .unwrap_or(u32::MAX)
        .max(1);
    let mut frames: Vec<u32> = if keys_only {
        let mut starts: Vec<u32> = timeline
            .layers()
            .iter()
            .flat_map(|l| l.spans().iter().map(|s| s.start()))
            .filter(|f| *f < count)
            .collect();
        starts.push(0);
        starts.sort_unstable();
        starts.dedup();
        starts
    } else {
        (0..count).collect()
    };
    frames.truncate(MAX_SHOWN);
    frames
}

impl Workspace {
    /// Opens or closes the Frame Picker.
    pub(super) fn toggle_graphic_frames(&mut self) {
        self.graphic_frames.open = !self.graphic_frames.open;
    }

    /// The selected Graphic's symbol and its frame setting, when the selection is Graphics (the
    /// first one's).
    fn picked_graphic(&self) -> Option<(SymbolId, Playback)> {
        let scene = self.scene_id()?;
        let (at, playback, _) = *self.selected_graphics().first()?;
        match ops::find_element(self.document(), scene, at)? {
            flare_document::Content::Instance(instance) => Some((instance.symbol(), playback)),
            _ => None,
        }
    }

    /// The Frame Picker window, while it is open.
    pub(super) fn graphic_frames_window(&mut self, ctx: &egui::Context) {
        if !self.graphic_frames.open {
            return;
        }
        let mut open = true;
        egui::Window::new(tr!(self, "msg-frame-picker-title"))
            .id(egui::Id::NULL.with("graphic frame picker"))
            .open(&mut open)
            .default_size([420.0, 360.0])
            .resizable(true)
            .show(ctx, |ui| self.graphic_frames_contents(ui));
        self.graphic_frames.open &= open;
    }

    fn graphic_frames_contents(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let keys = tr!(self, "msg-frame-picker-keyframes");
            let all = tr!(self, "msg-frame-picker-all");
            ui.selectable_value(&mut self.graphic_frames.keys_only, true, keys);
            ui.selectable_value(&mut self.graphic_frames.keys_only, false, all);
            ui.separator();
            ui.label(tr!(self, "msg-frame-picker-size"));
            ui.add(
                egui::Slider::new(&mut self.graphic_frames.size, SMALLEST..=LARGEST)
                    .show_value(false),
            );
        });
        ui.separator();
        let Some((symbol, playback)) = self.picked_graphic() else {
            ui.weak(tr!(self, "msg-frame-picker-none"));
            return;
        };
        let Some(timeline) = self.document().symbol(symbol).map(|s| s.timeline().clone()) else {
            return;
        };
        let frames = offered_frames(&timeline, self.graphic_frames.keys_only);
        let size = self.graphic_frames.size;
        self.keep_pictures_for(symbol, size, &frames);
        let mut drawn = 0;
        let mut picked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for frame in frames {
                        if !self.graphic_frames.pictures.contains_key(&frame)
                            && drawn < DRAWN_AT_ONCE
                        {
                            drawn += 1;
                            if let Some(picture) =
                                self.draw_symbol_frame(ui.ctx(), symbol, frame, size)
                            {
                                self.graphic_frames.pictures.insert(frame, picture);
                            }
                        }
                        let chosen = playback.first_frame == frame;
                        let clicked = ui
                            .vertical(|ui| {
                                ui.set_width(size + 8.0);
                                let response = match self.graphic_frames.pictures.get(&frame) {
                                    Some(picture) => ui.add(
                                        egui::Button::image(
                                            egui::Image::new(picture)
                                                .fit_to_exact_size(egui::vec2(size, size)),
                                        )
                                        .selected(chosen),
                                    ),
                                    None => ui.add_sized(
                                        [size + 8.0, size + 8.0],
                                        egui::Button::new("…").selected(chosen),
                                    ),
                                };
                                ui.small((frame + 1).to_string());
                                response.clicked()
                            })
                            .inner;
                        if clicked {
                            picked = Some(frame);
                        }
                    }
                });
            });
        if drawn == DRAWN_AT_ONCE {
            ui.ctx().request_repaint();
        }
        if let Some(frame) = picked {
            self.change_selection_playback(|p| Playback {
                first_frame: frame,
                ..p
            });
        }
    }

    /// Forgets the pictures drawn for another symbol, size or revision of the project, and works
    /// out the area every picture of `symbol` shows: the art of all `frames`.
    fn keep_pictures_for(&mut self, symbol: SymbolId, size: f32, frames: &[u32]) {
        let key = (symbol, self.session.revision(), size.round() as u32);
        if self.graphic_frames.drawn_for == Some(key) {
            return;
        }
        self.graphic_frames.drawn_for = Some(key);
        self.graphic_frames.pictures.clear();
        self.graphic_frames.view = None;
        let Some((scratch, scene)) = flare_editor::symbol_workspace(self.document(), symbol) else {
            return;
        };
        let Some(timeline) = scratch
            .scenes()
            .iter()
            .find(|s| s.id() == scene)
            .map(|s| s.timeline())
        else {
            return;
        };
        let mut view: Option<Rect> = None;
        for frame in frames {
            let spans: Vec<SpanRef> = timeline
                .layers()
                .iter()
                .filter_map(|layer| {
                    let span = layer.span_at(*frame)?;
                    Some((layer.id(), span.start(), span.element_count()))
                })
                .flat_map(|(layer, start, count)| {
                    (0..count).map(move |element| SpanRef {
                        layer,
                        start,
                        element,
                    })
                })
                .collect();
            for rect in ops::spans_bounds_at(&scratch, scene, &spans, *frame) {
                view = Some(view.map_or(rect, |v| v.union(rect)));
            }
        }
        self.graphic_frames.view = view;
    }

    /// Frame `frame` of `symbol` drawn to fit a square of `size` points, over the area all the
    /// offered frames share, so the pictures line up.
    fn draw_symbol_frame(
        &self,
        ctx: &egui::Context,
        symbol: SymbolId,
        frame: u32,
        size: f32,
    ) -> Option<egui::TextureHandle> {
        let view = self.graphic_frames.view?;
        let (w, h) = (view.width().max(1.0), view.height().max(1.0));
        let scale = (size / w).min(size / h);
        let (pw, ph) = (
            (w * scale).ceil().max(1.0) as u32,
            (h * scale).ceil().max(1.0) as u32,
        );
        let (scratch, scene) = flare_editor::symbol_workspace(self.document(), symbol)?;
        let drawn = flare_eval::evaluate_frame(&scratch, scene, frame).ok()?;
        let viewport = flare_render::Viewport {
            x: f64::from(view.min.x),
            y: f64::from(view.min.y),
            width: f64::from(w),
            height: f64::from(h),
        };
        let image =
            flare_render::render_viewport(&drawn, &viewport, pw, ph, flare_core::Rgba8::WHITE)
                .ok()?;
        let picture =
            egui::ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], image.rgba());
        Some(ctx.load_texture(
            format!("frame-picker-{frame}"),
            picture,
            egui::TextureOptions::LINEAR,
        ))
    }
}
