//! Variable-width strokes, as Animate's Width tool makes them. A shape's stroke can carry a
//! [`WidthProfile`]: width points along each subpath, each giving a half-width on the left and on
//! the right as a factor of the stroke's own width. The stroke's width is the nominal one, so
//! changing it scales the whole profile. Between points the widths follow a monotone cubic: they
//! pass through every point and never overshoot one, so a taper never bulges past its end or dips
//! below zero. Outside the first and last point the width holds.
//!
//! The profile is kept on the shape, beside its stroke, so a shape with no profile is drawn and
//! stored exactly as before. [`variable_outline`] turns a path and a profile into the closed
//! outline a renderer or a vector export fills, and [`place_on_stroke`] finds the place on a
//! stroke a point is nearest to, for the Width tool and for the command line.

mod measure;
mod monotone;
mod outline;
mod place;
mod preset;
mod profile;

#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod tests;

pub use outline::variable_outline;
pub use place::{StrokePlace, place_on_stroke, section_at, sections_at};
pub use preset::ProfilePreset;
pub use profile::{MAX_WIDTH_FACTOR, MAX_WIDTH_POINTS, WidthError, WidthPoint, WidthProfile};
