//! What several tools share: finding a span, where things are, copies of what a span holds, path
//! editing, and cutting a shape's fill and line by an area (the Eraser's and Merge Drawing's).
//! A tool's own folder holds everything else about it.

pub(crate) mod bent_bounds;
pub mod bounds;
pub(crate) mod content;
pub(crate) mod cut;
pub(crate) mod cut_width;
mod many;
pub(crate) mod path_edit;
mod span;

pub(crate) use bounds::content_bounds;
pub use bounds::{
    instance_frame_at, shape_bounds, span_bounds, spans_bounds, spans_bounds_at, symbol_bounds,
};
pub(crate) use content::{fresh_content, new_layer_with, transform_shape, transform_shape_as};
pub(crate) use many::by_span;
pub use many::{each_element, each_element_with};
pub(crate) use span::scene_timeline;
pub use span::{SpanRef, find_element, find_span};
pub(crate) use span::{remove_element, replace_element, replace_span};

#[cfg(test)]
mod tests;
