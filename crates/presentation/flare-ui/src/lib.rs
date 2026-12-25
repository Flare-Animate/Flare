//! Shared egui building blocks: the palette and type, the icon set, small widgets (number fields that work out arithmetic typed into them among them), the stage's
//! pan, zoom and turn math, and a modifier tapped on its own. Front ends (`flare-animate`)
//! assemble them into a workspace.
#![forbid(unsafe_code)]

pub mod chrome;
pub mod color_picker;
pub mod dialog;
pub mod fields;
pub mod icons;
mod number_field;
pub mod scale;
pub mod splash;
pub mod tap;
pub mod theme;
pub mod view;

pub use number_field::{number_field, parse_number};
