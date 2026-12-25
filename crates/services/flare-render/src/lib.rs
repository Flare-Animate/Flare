//! CPU rasterization of an evaluated frame with vello_cpu.
//!
//! Document units map 1:1 to pixels with the origin at the top-left. Output is straight
//! (non-premultiplied) 8-bit sRGB RGBA. This crate owns only drawing; timeline evaluation
//! lives in `flare-eval` and the file formats elsewhere.
#![forbid(unsafe_code)]

mod backdrop;
mod bitmap_fill;
mod blend;
mod effects;
mod hit;
mod image;
mod image_formats;
mod ink;
mod limits;
mod onion_cache;
mod outline;
mod paint;
mod pattern;
mod render;
mod shader;
mod view_alpha;
mod viewport;
mod warp;

pub use backdrop::{Backdrop, no_transparency};
pub use hit::{PaintHit, hit_test, hit_test_all, hit_test_near, paint_hits};
pub use image::{Image, PremultipliedImage, StillFormat};
pub use image_formats::MAX_ICO_SIDE;
pub use ink::{ink_bounds, ink_mask};
pub use limits::{MAX_DIMENSION, MAX_PIXELS, RenderError};
pub use onion_cache::{
    MAX_KEPT_BYTES, MAX_KEPT_GHOSTS, OnionCache, OnionCacheStats, render_onion_viewport_cached,
};
pub use outline::{outline_layers, render_onion_outlines_viewport, render_outline_mode_viewport};
pub use render::{
    render, render_onion, render_onion_viewport, render_viewport, render_viewport_premultiplied,
};
pub use shader::{
    MAX_SHADER_STACK, ShaderRenderError, apply_shader, apply_shader_stack, render_shader,
};
pub use view_alpha::{has_view_alpha, render_stage_viewport};
pub use viewport::Viewport;

#[cfg(test)]
#[allow(unused_imports)]
use flare_core::Rgba8;
#[cfg(test)]
#[allow(unused_imports)]
use render::{MAX_RENDER_THREADS, PARALLEL_MIN_SHAPES, available_cores, rasterize, render_threads};

#[cfg(test)]
mod onion_cache_tests;
#[cfg(test)]
mod tests;
