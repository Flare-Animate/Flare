//! A tour being walked.

use crate::{Completion, Rect, Step, Targets, Tour};

/// Where the current step's callout points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// Light this rectangle.
    Spotlight(Rect),
    /// The target is not on screen: a centred note, with no hole in the dimming.
    Centered,
}

/// One walk through a tour. It holds only the position, so it is cheap to keep in the window.
#[derive(Debug, Clone, Copy)]
pub struct TourRun {
    tour: Tour,
    index: usize,
    /// Set when the last step was passed, until the next `start`.
    finished: bool,
    /// Whether the step's `prepare` has been handed out.
    prepared: bool,
}

impl TourRun {
    /// Starts `tour` on its first step. A tour with no steps starts finished.
    #[must_use]
    pub fn start(tour: Tour) -> Self {
        Self {
            tour,
            index: 0,
            finished: tour.steps.is_empty(),
            prepared: false,
        }
    }

    #[must_use]
    pub fn tour(&self) -> &Tour {
        &self.tour
    }

    /// The step shown now; `None` once the tour is over.
    #[must_use]
    pub fn step(&self) -> Option<&Step> {
        if self.finished {
            None
        } else {
            self.tour.steps.get(self.index)
        }
    }

    /// The step number, from 0.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.tour.steps.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tour.steps.is_empty()
    }

    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    #[must_use]
    pub fn is_first(&self) -> bool {
        self.index == 0
    }

    #[must_use]
    pub fn is_last(&self) -> bool {
        self.index + 1 >= self.tour.steps.len()
    }

    /// Goes on; past the last step the tour is finished.
    pub fn next(&mut self) {
        if self.finished {
            return;
        }
        if self.is_last() {
            self.finished = true;
        } else {
            self.index += 1;
            self.prepared = false;
        }
    }

    /// Goes back one step; on the first, nothing changes.
    pub fn back(&mut self) {
        if !self.finished && self.index > 0 {
            self.index -= 1;
            self.prepared = false;
        }
    }

    /// Ends the tour where it is.
    pub fn skip(&mut self) {
        self.finished = true;
    }

    /// Something the person did. When the current step waits for exactly this, the tour goes on
    /// and the answer is true; any other event changes nothing.
    pub fn observe(&mut self, event: &str) -> bool {
        match self.step().map(|s| s.done) {
            Some(Completion::On(wanted)) if wanted == event => {
                self.next();
                true
            }
            _ => false,
        }
    }

    /// What the current step wants opened first, once per visit to the step.
    pub fn take_prepare(&mut self) -> Option<&'static str> {
        if self.prepared {
            return None;
        }
        self.prepared = true;
        self.step().and_then(|s| s.prepare)
    }

    /// Where the current step points, given what the interface has drawn.
    #[must_use]
    pub fn placement(&self, targets: &Targets) -> Option<Placement> {
        let step = self.step()?;
        Some(match targets.get(step.target) {
            Some(rect) => Placement::Spotlight(rect),
            None => Placement::Centered,
        })
    }
}
