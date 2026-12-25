//! Editing operations built on commands: frame and keyframe operations, and in-place symbol
//! editing support. Each turns what the user did into the commands that do it.
#![forbid(unsafe_code)]

mod camera;
pub mod carry;
mod context;
pub mod explorer;
pub mod find;
pub mod frame_picker;
pub mod frames;
pub mod import_into;
pub mod layer_ops;
pub mod layers_to_symbol;
pub mod loop_range;
pub mod media;
pub mod model_library;
pub mod rig_library;
pub mod shader_edit;
pub mod shader_library;
pub mod stop_motion_library;
pub mod timeline_view;

pub use camera::{MAX_CAMERA_FRAME, camera_now, set_camera_key, set_camera_key_named};
pub use context::symbol_workspace;
