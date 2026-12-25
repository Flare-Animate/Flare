//! What the editor does after a bug in one of its frames was caught before it closed the
//! program: it drops what was half done and keeps the work safe.

use super::*;

impl Workspace {
    /// After a fault (a panic caught by the window) in the frame just shown: what the pointer
    /// was in the middle of is dropped, the Selection tool is taken up, the unsaved work is
    /// written to a recovery file at the next frame, and the status bar says so.
    pub fn recover_from_fault(&mut self) {
        self.cancel_drag();
        self.pen.clear();
        self.set_tool(Tool::Select);
        // The next frame's autosave writes at once, whatever the interval.
        self.recovery.last = None;
        self.report(tr!(self, "msg-fault-recovered"));
    }
}
