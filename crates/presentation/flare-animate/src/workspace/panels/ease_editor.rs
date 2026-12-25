//! The Edit Ease window of a classic tween, as Animate's: presets drawn as their curves (Classic,
//! Linear, Hold, and Sine to Elastic, each In, Out and In-Out), a large curve whose two handles are
//! dragged to make a custom ease, the overshoot of Back and the spring of Elastic, and, when Preview
//! is ticked, a ball that moves as the tween will.
//!
//! Everything goes through the selected span's ease and interpolation (`set_selection_ease`,
//! `set_selection_interp`), so each pick and each finished drag is one undo step and the command
//! line and the MCP server set the same things. A drag changes a working copy only, shown while
//! the button is held.
//!
//! With "One curve for all properties" off, as in Animate's Custom Ease, the position, the
//! rotation, the scale and the color each have a curve of their own, picked by their tabs
//! (`PropertyEases` on the keyframe); parting them starts each on the curve they shared. The
//! gallery and the large curve are drawn by `ease_curves`.

use flare_document::{PropertyEases, SpanInterp, TweenProperty};
use flare_tools::ops;
use flare_tween::{Easing, HandleKind, Interpolation, Params};

use crate::workspace::Workspace;

/// The families of the gallery, a row each, with In, Out and In-Out across.
pub(super) const FAMILIES: [Interpolation; 10] = [
    Interpolation::Sine,
    Interpolation::Quad,
    Interpolation::Cubic,
    Interpolation::Quart,
    Interpolation::Quint,
    Interpolation::Expo,
    Interpolation::Circ,
    Interpolation::Back,
    Interpolation::Bounce,
    Interpolation::Elastic,
];
pub(super) const EASINGS: [Easing; 3] = [Easing::In, Easing::Out, Easing::InOut];

/// A preset tile's side, and the large curve's.
pub(super) const TILE: f32 = 30.0;
pub(super) const GRAPH: f32 = 230.0;
/// The large curve shows a little below 0 and above 1, for Back and Elastic.
pub(super) const LOW: f64 = -0.45;
pub(super) const HIGH: f64 = 1.45;
/// How close a press must be to grab a handle, in points.
pub(super) const GRAB: f32 = 10.0;
/// One run of the preview ball, and the rest at its end, in seconds.
pub(super) const RUN: f64 = 1.2;
pub(super) const REST: f64 = 0.5;

/// The window's own state; nothing here is saved.
#[derive(Default)]
pub(crate) struct EaseEditor {
    pub(crate) open: bool,
    /// The handle in hand (0 the start's, 1 the end's) and the custom handles as they would be.
    pub(super) drag: Option<(usize, [f64; 4])>,
    /// Back's or Elastic's settings while their slider is held.
    pub(super) params: Option<Params>,
    /// The part whose curve is edited, when the parts ease separately.
    pub(super) property: Option<TweenProperty>,
    /// Whether the ball runs under the curve: off until asked for, as it keeps the window
    /// redrawing and draws the eye.
    pub(crate) preview: bool,
}

/// What a tween eases by.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ease {
    /// Animate's classic ease, the -100 to 100 slider.
    Classic(i8),
    /// A family, or Linear or Hold, with its easing.
    Preset(SpanInterp),
    /// A cubic Bézier of two free handles.
    Custom(SpanInterp),
}

impl Ease {
    pub(super) fn of(interp: Option<SpanInterp>, ease: i8) -> Self {
        match interp {
            None => Self::Classic(ease),
            Some(i) if i.interpolation() == Interpolation::Bezier => Self::Custom(i),
            Some(i) => Self::Preset(i),
        }
    }

    pub(super) fn fraction(&self, t: f64) -> f64 {
        match self {
            Self::Classic(ease) => flare_eval::eased(t, *ease),
            Self::Preset(i) | Self::Custom(i) => i.fraction(t),
        }
    }

    /// Bézier handles that draw this ease, or come close: where a drag of the large curve's
    /// handles starts from. A classic ease is a quadratic, which a cubic draws exactly.
    pub(super) fn handles(&self) -> [f64; 4] {
        let third = 1.0 / 3.0;
        match self {
            Self::Custom(i) => i.handles(),
            Self::Classic(ease) => {
                let k = f64::from(*ease) / f64::from(flare_document::MAX_EASE);
                [third, (1.0 + k) * third, -third, (k - 1.0) * third]
            }
            Self::Preset(i) => match (i.interpolation(), i.easing()) {
                (Interpolation::Linear | Interpolation::Constant, _) => {
                    [third, third, -third, -third]
                }
                (_, Easing::In) => [0.42, 0.0, 0.0, 0.0],
                (_, Easing::Out) => [0.0, 0.0, -0.42, 0.0],
                _ => [0.42, 0.0, -0.42, 0.0],
            },
        }
    }
}

pub(super) fn custom(handles: [f64; 4]) -> Option<SpanInterp> {
    SpanInterp::new(
        Interpolation::Bezier,
        Easing::Auto,
        HandleKind::Free,
        handles,
        Params::default(),
    )
    .ok()
}

pub(super) fn preset(family: Interpolation, easing: Easing, params: Params) -> Option<SpanInterp> {
    SpanInterp::new(family, easing, HandleKind::AutoClamped, [0.0; 4], params).ok()
}

/// A short name for an easing, as Animate's presets have.
pub(super) fn easing_name(easing: Easing) -> &'static str {
    match easing {
        Easing::In => "In",
        Easing::Out => "Out",
        Easing::InOut | Easing::Auto => "In-Out",
    }
}

/// A family's name as the presets show it.
pub(super) fn family_name(family: Interpolation) -> String {
    let name = family.name();
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What the tween eases by, as one line: the summary in Properties.
pub(super) fn ease_summary(
    interp: Option<SpanInterp>,
    classic: &str,
    custom: &str,
    hold: &str,
) -> String {
    match Ease::of(interp, 0) {
        Ease::Classic(_) => classic.to_owned(),
        Ease::Custom(_) => custom.to_owned(),
        Ease::Preset(i) => match i.interpolation() {
            Interpolation::Linear => "Linear".to_owned(),
            Interpolation::Constant => hold.to_owned(),
            family => format!("{} {}", family_name(family), easing_name(i.easing())),
        },
    }
}

impl Workspace {
    /// The Edit Ease window, while it is open.
    pub(in crate::workspace) fn ease_editor_window(&mut self, ctx: &egui::Context) {
        if !self.ease_editor.open {
            return;
        }
        let mut open = true;
        let title = tr!(self, "ease-title");
        egui::Window::new(title)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| self.ease_editor_contents(ui, false));
        if !open {
            // The preview stays as it was asked for, for the next tween.
            self.ease_editor = EaseEditor {
                preview: self.ease_editor.preview,
                ..EaseEditor::default()
            };
        }
    }

    /// What Edit Ease shows, in its window or in the Frame tab of Properties: one ease for all
    /// parts or one each, the presets and the large curve with its handles. `stacked` puts the
    /// curve first and the presets under it, for the narrow panel; the window has them side by
    /// side.
    pub(in crate::workspace) fn ease_editor_contents(&mut self, ui: &mut egui::Ui, stacked: bool) {
        let words = Words::new(self);
        let tweened = self
            .selection_tween()
            .is_some_and(|t| t != flare_document::Tween::None);
        if !tweened {
            ui.weak(&words.no_tween);
            return;
        }
        let (main, ease) = (self.selection_interp(), self.selection_ease().unwrap_or(0));
        let eases = self.selection_property_eases();
        // The part edited: none while one ease serves all.
        let part = eases.map(|_| self.ease_editor.property.unwrap_or(TweenProperty::Position));
        let now = match part.and_then(|p| eases.and_then(|e| e.get(p))) {
            Some(own) => Ease::of(Some(own), 0),
            None => Ease::of(main, ease),
        };
        let mut chosen: Option<Option<SpanInterp>> = None;
        let mut classic: Option<i8> = None;
        let mut separate: Option<bool> = None;
        let mut one = eases.is_none();
        if ui.checkbox(&mut one, &words.one_for_all).changed() {
            separate = Some(!one);
        }
        if let Some(part) = part {
            ui.horizontal_wrapped(|ui| {
                for (p, name) in TweenProperty::ALL.into_iter().zip(&words.parts) {
                    if ui.selectable_label(p == part, name).clicked() {
                        self.ease_editor.property = Some(p);
                    }
                }
            });
        }
        ui.separator();
        if stacked {
            self.ease_curve(ui, now, &words, &mut chosen, &mut classic);
            ui.add_space(4.0);
            egui::ScrollArea::horizontal()
                .id_salt("ease-presets-in-panel")
                .show(ui, |ui| self.ease_gallery(ui, now, &words, &mut chosen));
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| self.ease_gallery(ui, now, &words, &mut chosen));
                ui.separator();
                ui.vertical(|ui| self.ease_curve(ui, now, &words, &mut chosen, &mut classic));
            });
        }
        // The ball runs along the curve: a few times a second is enough to read it.
        if self.ease_editor.preview {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        match (chosen, part) {
            (Some(interp), Some(part)) => self.set_selection_property_ease(part, interp),
            (Some(interp), None) => self.set_selection_interp(interp),
            _ => {}
        }
        if let Some(ease) = classic {
            self.set_selection_ease(ease);
        }
        // Parting the eases starts every part on the one they shared, a classic ease as the
        // custom curve that draws it exactly.
        match separate {
            Some(true) => {
                let shared = main.or_else(|| custom(Ease::Classic(ease).handles()));
                let all = TweenProperty::ALL
                    .into_iter()
                    .fold(PropertyEases::default(), |e, p| e.with(p, shared));
                self.set_selection_property_eases(Some(all));
            }
            Some(false) => self.set_selection_property_eases(None),
            None => {}
        }
    }

    /// The selected tween's eases per part, when its parts ease separately.
    pub(in crate::workspace) fn selection_property_eases(&self) -> Option<PropertyEases> {
        let (at, scene) = (self.selected?, self.scene_id()?);
        ops::find_span(self.document(), scene, at)?.property_eases()
    }

    /// Gives the selected tween's parts an ease each, or one for all again: one undo step.
    pub(in crate::workspace) fn set_selection_property_eases(
        &mut self,
        eases: Option<PropertyEases>,
    ) {
        let (Some(at), Some(scene)) = (self.selected, self.scene_id()) else {
            return;
        };
        if let Some(commands) = ops::set_property_eases(self.document(), scene, at, eases) {
            self.run_batch(commands, "change the tween's eases");
        }
    }

    /// Gives one part of the selected tween an ease of its own: one undo step.
    pub(in crate::workspace) fn set_selection_property_ease(
        &mut self,
        part: TweenProperty,
        ease: Option<SpanInterp>,
    ) {
        let (Some(at), Some(scene)) = (self.selected, self.scene_id()) else {
            return;
        };
        if let Some(commands) = ops::set_property_ease(self.document(), scene, at, part, ease) {
            self.run_batch(commands, "change the tween's ease");
        }
    }
}

/// The window's words, fetched before it is drawn.
pub(super) struct Words {
    pub(super) classic: String,
    pub(super) hold: String,
    pub(super) ease: String,
    pub(super) overshoot: String,
    pub(super) amplitude: String,
    pub(super) period: String,
    pub(super) drag_hint: String,
    pub(super) no_tween: String,
    pub(super) one_for_all: String,
    pub(super) preview: String,
    /// Position, Rotation, Scale and Color, in `TweenProperty::ALL`'s order.
    pub(super) parts: [String; 4],
}

impl Words {
    fn new(ws: &Workspace) -> Self {
        Self {
            classic: tr!(ws, "ease-classic"),
            hold: tr!(ws, "ease-hold"),
            ease: tr!(ws, "prop-ease"),
            overshoot: tr!(ws, "ease-overshoot"),
            amplitude: tr!(ws, "ease-amplitude"),
            period: tr!(ws, "ease-period"),
            drag_hint: tr!(ws, "ease-drag-hint"),
            no_tween: tr!(ws, "ease-no-tween"),
            one_for_all: tr!(ws, "ease-one-for-all"),
            preview: tr!(ws, "ease-preview"),
            parts: [
                tr!(ws, "ease-position"),
                tr!(ws, "ease-rotation"),
                tr!(ws, "ease-scale"),
                tr!(ws, "ease-color"),
            ],
        }
    }
}

#[cfg(test)]
#[path = "ease_editor_tests.rs"]
mod tests;
