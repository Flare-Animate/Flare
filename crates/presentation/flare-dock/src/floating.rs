//! Panels out of the dock: floating in a window of their own, or closed. Animate's panels can be
//! torn off into windows, closed, and opened again from the Window menu; any panel that can be
//! kept in the strip can be here too. The stage, the tool strip, the timeline and the output are
//! the frame of the workspace and stay docked.

use crate::arrange;
use crate::{Floating, Layout, LayoutError, Pane};

/// Where a panel torn off the dock floats when nothing else says, and how large it is.
pub const FLOAT_AT: [f32; 2] = [200.0, 120.0];
pub const FLOAT_SIZE: [f32; 2] = [280.0, 360.0];

impl Layout {
    /// Whether `pane` floats in a window of its own.
    pub fn is_floating(&self, pane: Pane) -> bool {
        self.floating.iter().any(|f| f.pane == pane)
    }

    /// Whether `pane` is closed, shown nowhere until Window brings it back.
    pub fn is_closed(&self, pane: Pane) -> bool {
        self.closed.contains(&pane)
    }

    /// Takes `pane` out of wherever it is (docked, in the strip or floating).
    fn take_out(&mut self, pane: Pane) {
        arrange::remove(&mut self.tree, pane);
        self.strip.retain(|p| *p != pane);
        self.floating.retain(|f| f.pane != pane);
        self.closed.retain(|p| *p != pane);
    }

    fn refuse_unless_movable(pane: Pane) -> Result<(), LayoutError> {
        if pane.can_collapse() {
            Ok(())
        } else {
            Err(LayoutError::Invalid(format!(
                "the {} panel stays docked",
                pane.title()
            )))
        }
    }

    /// Tears `pane` off into a window of its own at `at`, `size` points large.
    pub fn float(&mut self, pane: Pane, at: [f32; 2], size: [f32; 2]) -> Result<(), LayoutError> {
        Self::refuse_unless_movable(pane)?;
        self.take_out(pane);
        self.floating.push(Floating { pane, at, size });
        Ok(())
    }

    /// Closes `pane`: it shows nowhere until Window opens it again, docked.
    pub fn close(&mut self, pane: Pane) -> Result<(), LayoutError> {
        Self::refuse_unless_movable(pane)?;
        self.take_out(pane);
        self.closed.push(pane);
        Ok(())
    }

    /// Notes where a floating panel's window was moved or resized to, so it opens there again.
    pub fn moved_floating(&mut self, pane: Pane, at: [f32; 2], size: [f32; 2]) {
        let fine = at.iter().chain(&size).all(|v| v.is_finite()) && size.iter().all(|v| *v > 0.0);
        if let Some(f) = self.floating.iter_mut().find(|f| f.pane == pane)
            && fine
        {
            (f.at, f.size) = (at, size);
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "floating_tests.rs"]
mod tests;
