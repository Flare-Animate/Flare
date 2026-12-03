//! The tours: a welcome walk through the window, and one tour for each lesson on the Learn page
//! (Draw, Frames, Symbols, Animate, Rig, Effects, Publish), with the lessons' own words.

use crate::{Step, Tour};

/// The first-run walk through the window.
pub const WELCOME: Tour = Tour {
    id: "welcome",
    title: "tour-welcome-title",
    steps: &[
        Step::new("menu.file", "tour-welcome-menus"),
        Step::new("panel.tools", "tour-welcome-tools"),
        Step::new("panel.stage", "tour-welcome-stage"),
        Step::new("panel.timeline", "tour-welcome-timeline"),
        Step::new("panel.library", "tour-welcome-library").opening("show-library"),
        Step::new("panel.properties", "tour-welcome-properties").opening("show-properties"),
        Step::new("bar.publish", "tour-welcome-publish"),
    ],
};

const DRAW: Tour = Tour {
    id: "draw",
    title: "learn-draw-title",
    steps: &[
        Step::new("tool.pencil", "learn-draw-step-1").on("tool.pencil"),
        Step::new("panel.stage", "learn-draw-step-2"),
        Step::new("panel.tools", "learn-draw-step-3"),
    ],
};

const FRAMES: Tour = Tour {
    id: "frames",
    title: "learn-frames-title",
    steps: &[
        Step::new("panel.timeline", "learn-frames-step-1").opening("show-timeline"),
        Step::new("panel.timeline", "learn-frames-step-2").on("action.insert-keyframe"),
        Step::new("panel.timeline", "learn-frames-step-3").on("action.play"),
    ],
};

const SYMBOLS: Tour = Tour {
    id: "symbols",
    title: "learn-symbols-title",
    steps: &[
        Step::new("panel.stage", "learn-symbols-step-1"),
        Step::new("panel.stage", "learn-symbols-step-2").on("action.new-symbol"),
        Step::new("panel.library", "learn-symbols-step-3").opening("show-library"),
    ],
};

const ANIMATE: Tour = Tour {
    id: "animate",
    title: "learn-animate-title",
    steps: &[
        Step::new("panel.stage", "learn-animate-step-1"),
        Step::new("panel.timeline", "learn-animate-step-2")
            .opening("show-timeline")
            .on("action.motion-tween"),
        Step::new("panel.stage", "learn-animate-step-3"),
    ],
};

const RIG: Tour = Tour {
    id: "rig",
    title: "learn-rig-title",
    steps: &[
        Step::new("menu.window", "learn-rig-step-1").on("panel.rigs"),
        Step::new("panel.rigs", "learn-rig-step-2").opening("show-rigs"),
        Step::new("panel.timeline", "learn-rig-step-3"),
    ],
};

const EFFECTS: Tour = Tour {
    id: "effects",
    title: "learn-effects-title",
    steps: &[
        Step::new("menu.window", "learn-effects-step-1").on("panel.effects"),
        Step::new("panel.effects", "learn-effects-step-2").opening("show-effects"),
        Step::new("panel.effects", "learn-effects-step-3"),
    ],
};

const PUBLISH: Tour = Tour {
    id: "publish",
    title: "learn-publish-title",
    steps: &[
        Step::new("menu.file", "learn-publish-step-1").on("action.publish"),
        Step::new("bar.publish", "learn-publish-step-2"),
        Step::new("bar.publish", "learn-publish-step-3"),
    ],
};

/// Every tour: the welcome first, then the lessons in the order the Learn page lists them.
pub const TOURS: [Tour; 8] = [
    WELCOME, DRAW, FRAMES, SYMBOLS, ANIMATE, RIG, EFFECTS, PUBLISH,
];

/// The tour called `id`.
#[must_use]
pub fn tour(id: &str) -> Option<Tour> {
    TOURS.iter().find(|t| t.id == id).copied()
}
