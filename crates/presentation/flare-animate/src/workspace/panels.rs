//! The panels of the workspace, one module each: tools, properties, library, color, align and
//! transform, history and output, the timeline's toolbar, and the status bar.
//!
//! Controls that act on the document are real. Controls for features that do not exist yet are
//! drawn the same way but dimmed, with a hover note, using the mock helpers in `chrome`; each
//! is a place a later change fills in.

pub(super) const TOOL_ICON: f32 = 16.0;
pub(super) const BAR_ICON: f32 = 14.0;

mod align;
mod brush_gallery;
#[cfg(test)]
pub(in crate::workspace) use brush_gallery::BrushPick;
mod brush_options;
mod bucket_options;
mod color;
pub(crate) mod color_wells;
mod drawing_mode;
mod fps_field;
mod frame_picker;
mod grid_settings;
mod history;
mod layers_panel;
mod paint_brush_options;
mod sound_trim;
mod stroke_style;
pub(crate) use ease_editor::EaseEditor;
pub(crate) use motion_editor::MotionEditor;
mod ease_curves;
mod ease_editor;
mod info;
mod motion_editor;
mod motion_editor_ui;
mod onion_settings;
#[cfg(test)]
pub(super) use info::color_at as info_color_at;
#[cfg(test)]
pub(in crate::workspace) use properties::tool_paint;
pub(in crate::workspace) mod character;
pub(crate) mod effects;
pub(crate) mod effects_graph;
pub(crate) mod game;
mod game_events;
mod game_inspector;
mod game_layout;
mod game_lists;
mod game_scene;
mod layer_depth;
pub(crate) mod library;
pub(crate) mod library_media;
pub(crate) mod library_tree;
pub(crate) mod mannequin;
pub(crate) mod mannequin_marks;
pub(crate) mod mannequin_view;
mod new_shape_picture;
mod properties;
mod properties_object;
mod properties_primitive;
pub(crate) mod rigs;
pub(crate) mod shader_canvas;
pub(crate) mod shader_editor;
pub(crate) mod shader_layout;
pub(crate) mod shaders;
mod stage_bar;
mod steady_options;
pub mod stop_motion;
mod swatches;
#[cfg(test)]
mod tests;
mod timeline_bar;
pub(crate) mod timeline_frame_buttons;
pub(super) mod tool_options_labels;
pub(crate) mod tool_pins;
pub(crate) mod tool_slots;
pub(crate) mod tools;
