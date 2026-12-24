//! The Paint Brush, as Animate's: a drag lays a variable-width *line* in the stroke colour, not a
//! filled outline. Its width follows the pen's pressure through the brush's pressure curve and
//! its tapers, so the Width tool can reshape it afterwards, and a line of one width is a plain
//! stroke that merges like the Pencil's.
//!
//! The centre line is the Brush's own smoothed line ([`flare_tools::brush::BrushStroke::sides`]),
//! so a Paint Brush stroke and a Brush stroke of the same points follow the same path. The brush's
//! tip (its shape, angle and texture) does not apply: a width profile is symmetric across the line.

mod lay;
mod options;
mod profile;
mod stroke;
#[cfg(test)]
mod tests;

pub use lay::lay_paint_strokes;
pub use options::{PaintBrushOptions, SIZE_RANGE};
pub use profile::PROFILE_SAMPLES;
pub use stroke::{PaintLine, paint_line, paint_stroke_shape};
