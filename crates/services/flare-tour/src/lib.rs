//! The interactive tour: a walk through the real interface that dims it, lights one widget at a
//! time and says what it is for, as a game engine's first-run tutorial does.
//!
//! This crate is the logic only, with no window: a [`Tour`] is steps, each naming a target by a
//! stable id (`tool.pencil`, `menu.file`, `panel.timeline`), a message key, and what finishes it
//! (the Next button, or something the person does, reported as an event string). A [`TourRun`]
//! walks the steps; [`Targets`] holds where the interface drew each target this frame, so a step
//! whose widget is not on screen (a closed panel, a phone layout) falls back to a centred note
//! instead of pointing at nothing. The interface draws the overlay and feeds in the events.

mod content;
mod describe;
mod run;
mod step;
mod targets;

pub use content::{TOURS, WELCOME, tour};
pub use describe::describe;
pub use run::{Placement, TourRun};
pub use step::{Completion, Step, Tour};
pub use targets::{Rect, Targets};

#[cfg(test)]
mod tests;
