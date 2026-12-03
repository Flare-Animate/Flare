//! What a tour is made of.

/// What ends a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completion {
    /// The person presses Next.
    Manual,
    /// The person does this: the event string the interface reports when they do (`tool.pencil`,
    /// `panel.rigs`, `action.publish`). Next still works, so a step is never a trap.
    On(&'static str),
}

/// One step: where to look, what to say and how it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// The stable id of the widget to light (`tool.pencil`).
    pub target: &'static str,
    /// The message key of the text.
    pub text: &'static str,
    pub done: Completion,
    /// Something to open first so the target exists (`show-timeline`); the interface maps the
    /// word to its command and ignores one it does not know.
    pub prepare: Option<&'static str>,
}

impl Step {
    pub const fn new(target: &'static str, text: &'static str) -> Self {
        Self {
            target,
            text,
            done: Completion::Manual,
            prepare: None,
        }
    }

    /// The same step, finished by the person doing `event`.
    #[must_use]
    pub const fn on(mut self, event: &'static str) -> Self {
        self.done = Completion::On(event);
        self
    }

    /// The same step, opening `what` first.
    #[must_use]
    pub const fn opening(mut self, what: &'static str) -> Self {
        self.prepare = Some(what);
        self
    }
}

/// A named sequence of steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tour {
    pub id: &'static str,
    /// The message key of its name.
    pub title: &'static str,
    pub steps: &'static [Step],
}
