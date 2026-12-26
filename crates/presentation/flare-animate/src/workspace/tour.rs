//! The interactive tour in the window: the interface is dimmed, the widget a step points at is
//! lit, and a callout says what it is for, with Back, Next and Skip. The steps and their order are
//! `flare_tour`'s; this registers where each widget was drawn, reports what the person does, and
//! paints. The dimming is only paint, so the lit widget (and every other) still works: a step that
//! waits for an action finishes when the person does it.

use egui::{Align2, Color32, Context, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, vec2};
use flare_dock::Pane;
use flare_menubar::MenuAction;
use flare_tour::{Completion, Placement, TourRun};
use flare_ui::theme;

use super::*;

/// How far past the widget the light reaches, in points.
const HALO: f32 = 5.0;
/// The callout's width on a wide window, and the margin it keeps from the window's edge.
const CALLOUT_WIDTH: f32 = 300.0;
const EDGE: f32 = 12.0;
/// A guess at the callout's height, for choosing which side of the widget has room.
const CALLOUT_HEIGHT: f32 = 170.0;
/// Windows narrower than this get the callout as a sheet along the bottom.
const PHONE_WIDTH: f32 = 600.0;

fn to_tour(rect: Rect) -> flare_tour::Rect {
    flare_tour::Rect::new(rect.min.x, rect.min.y, rect.max.x, rect.max.y)
}

fn from_tour(rect: flare_tour::Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(rect.left, rect.top),
        Pos2::new(rect.right, rect.bottom),
    )
}

/// What the person has done, in the words the tours wait for.
fn action_event(action: MenuAction) -> Option<&'static str> {
    Some(match action {
        MenuAction::ShowRigs => "panel.rigs",
        MenuAction::ShowEffects => "panel.effects",
        MenuAction::ShowTimeline => "panel.timeline",
        MenuAction::ShowLibrary => "panel.library",
        MenuAction::Publish => "action.publish",
        MenuAction::NewSymbol | MenuAction::ConvertToSymbol => "action.new-symbol",
        MenuAction::ToggleMotionTween => "action.motion-tween",
        MenuAction::InsertKeyframe => "action.insert-keyframe",
        MenuAction::PlayPause => "action.play",
        _ => return None,
    })
}

/// The command a step's `prepare` word stands for.
fn prepare_action(word: &str) -> Option<MenuAction> {
    Some(match word {
        "show-timeline" => MenuAction::ShowTimeline,
        "show-library" => MenuAction::ShowLibrary,
        "show-properties" => MenuAction::ShowProperties,
        "show-rigs" => MenuAction::ShowRigs,
        "show-effects" => MenuAction::ShowEffects,
        _ => return None,
    })
}

impl Workspace {
    /// Starts the tour called `id` over the real workspace: Home is put away first. An unknown id
    /// does nothing.
    pub fn start_tour(&mut self, id: &str) {
        if let Some(tour) = flare_tour::tour(id) {
            self.home.welcome_seen = true;
            self.set_home(false);
            self.panels.collapsed = false;
            self.panels.menus_collapsed = false;
            self.tour = Some(TourRun::start(tour));
        }
    }

    /// Whether a tour is being walked.
    #[must_use]
    pub fn tour_active(&self) -> bool {
        self.tour.is_some()
    }

    /// Ends the tour.
    pub fn end_tour(&mut self) {
        self.tour = None;
    }

    /// Records where a widget was drawn this frame. Free when no tour runs.
    pub(super) fn tour_register(&mut self, id: &str, rect: Rect) {
        if self.tour.is_some() {
            self.tour_targets.register(id, to_tour(rect));
        }
    }

    pub(super) fn tour_register_pane(&mut self, pane: Pane, rect: Rect) {
        if self.tour.is_some() {
            let id = format!("panel.{}", pane.title().to_lowercase());
            self.tour_targets.register(&id, to_tour(rect));
        }
    }

    pub(super) fn tour_register_tool(&mut self, name: &str, rect: Rect) {
        if self.tour.is_some() {
            let id = format!("tool.{}", name.to_lowercase());
            self.tour_targets.register(&id, to_tour(rect));
        }
    }

    pub(super) fn tour_register_menu(&mut self, title: &str, rect: Rect) {
        if self.tour.is_some() {
            let id = format!("menu.{}", title.to_lowercase());
            self.tour_targets.register(&id, to_tour(rect));
        }
    }

    /// The person did something; the step that waits for it is done.
    pub(super) fn tour_event(&mut self, event: &str) {
        if let Some(run) = self.tour.as_mut() {
            run.observe(event);
        }
    }

    pub(super) fn tour_action(&mut self, action: MenuAction) {
        if self.tour.is_some()
            && let Some(event) = action_event(action)
        {
            self.tour_event(event);
        }
    }

    pub(super) fn tour_tool(&mut self, tool: Tool) {
        if tool == Tool::Pencil {
            self.tour_event("tool.pencil");
        }
    }

    /// Draws the overlay for the current step, at the end of the frame so every widget it could
    /// point at has been registered.
    pub(super) fn tour_window(&mut self, ctx: &Context) {
        let Some(mut run) = self.tour else {
            return;
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            run.skip();
        }
        let Some(step) = run.step().copied() else {
            self.tour = None;
            return;
        };
        if self.tour_targets.get(step.target).is_none()
            && let Some(word) = run.take_prepare()
            && let Some(action) = prepare_action(word)
        {
            self.tour = Some(run);
            self.perform(action);
            ctx.request_repaint();
            return;
        }
        let screen = ctx.content_rect();
        let placement = run
            .placement(&self.tour_targets)
            .unwrap_or(Placement::Centered);
        let lit = match placement {
            Placement::Spotlight(rect) => Some(from_tour(rect).expand(HALO).intersect(screen)),
            Placement::Centered => None,
        };
        paint_dim(ctx, screen, lit);
        let mut action = TourAction::None;
        let phone = screen.width() < PHONE_WIDTH;
        let area = egui::Area::new(Id::NULL.with("tour-callout"))
            .order(Order::Tooltip)
            .interactable(true);
        let area = match callout_position(screen, lit, phone) {
            Anchor::Bottom => area.anchor(Align2::CENTER_BOTTOM, vec2(0.0, -EDGE)),
            Anchor::Center => area.anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)),
            Anchor::At(pos) => area.fixed_pos(pos),
        };
        area.show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(theme::panel_raised())
                .stroke(Stroke::new(1.5, theme::accent()))
                .inner_margin(14.0)
                .show(ui, |ui| {
                    let width = if phone {
                        screen.width() - 2.0 * EDGE - 28.0
                    } else {
                        CALLOUT_WIDTH
                    };
                    ui.set_width(width.max(160.0));
                    action = self.tour_callout(ui, &run, &step);
                });
        });
        match action {
            TourAction::Next => run.next(),
            TourAction::Back => run.back(),
            TourAction::Skip => run.skip(),
            TourAction::None => {}
        }
        self.tour = if run.is_finished() { None } else { Some(run) };
        ctx.request_repaint();
    }

    fn tour_callout(
        &self,
        ui: &mut egui::Ui,
        run: &TourRun,
        step: &flare_tour::Step,
    ) -> TourAction {
        let mut action = TourAction::None;
        let n = (run.index() + 1).to_string();
        let total = run.len().to_string();
        ui.label(
            egui::RichText::new(tr!(self, "tour-step", &[("n", &n), ("total", &total)]))
                .color(theme::text_dim())
                .size(11.0),
        );
        ui.add_space(4.0);
        ui.label(egui::RichText::new(self.tr(step.text)).size(14.0));
        if matches!(step.done, Completion::On(_)) {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(tr!(self, "tour-do-it"))
                    .color(theme::accent())
                    .size(12.0),
            );
        }
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!run.is_first(), egui::Button::new(tr!(self, "tour-back")))
                .clicked()
            {
                action = TourAction::Back;
            }
            let next = if run.is_last() {
                tr!(self, "tour-done")
            } else {
                tr!(self, "tour-next")
            };
            if ui
                .add(egui::Button::new(next).fill(theme::accent()))
                .clicked()
            {
                action = TourAction::Next;
            }
            if !run.is_last() && ui.button(tr!(self, "tour-skip")).clicked() {
                action = TourAction::Skip;
            }
        });
        action
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TourAction {
    None,
    Next,
    Back,
    Skip,
}

pub(super) enum Anchor {
    Bottom,
    Center,
    At(Pos2),
}

/// Dims everything except `lit`, as four bars around it, and rings the lit widget.
fn paint_dim(ctx: &Context, screen: Rect, lit: Option<Rect>) {
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::NULL.with("tour-dim")));
    let dim = Color32::from_black_alpha(150);
    match lit {
        None => {
            painter.rect_filled(screen, 0.0, dim);
        }
        Some(hole) => {
            let bars = [
                Rect::from_min_max(screen.min, Pos2::new(screen.max.x, hole.min.y)),
                Rect::from_min_max(Pos2::new(screen.min.x, hole.max.y), screen.max),
                Rect::from_min_max(
                    Pos2::new(screen.min.x, hole.min.y),
                    Pos2::new(hole.min.x, hole.max.y),
                ),
                Rect::from_min_max(
                    Pos2::new(hole.max.x, hole.min.y),
                    Pos2::new(screen.max.x, hole.max.y),
                ),
            ];
            for bar in bars {
                painter.rect_filled(bar, 0.0, dim);
            }
            painter.rect_stroke(
                hole,
                6.0,
                Stroke::new(2.5, theme::accent()),
                StrokeKind::Outside,
            );
        }
    }
}

/// Where the callout goes: a sheet at the bottom on a phone, beside the lit widget when there is
/// room (right, left, below, above), else in the middle of the window.
pub(super) fn callout_position(screen: Rect, lit: Option<Rect>, phone: bool) -> Anchor {
    let Some(lit) = lit else {
        return Anchor::Center;
    };
    if phone {
        return Anchor::Bottom;
    }
    let (w, h) = (CALLOUT_WIDTH + 28.0, CALLOUT_HEIGHT);
    let clamp_y = |y: f32| {
        y.clamp(
            screen.min.y + EDGE,
            (screen.max.y - h - EDGE).max(screen.min.y),
        )
    };
    let clamp_x = |x: f32| {
        x.clamp(
            screen.min.x + EDGE,
            (screen.max.x - w - EDGE).max(screen.min.x),
        )
    };
    let candidates = [
        (
            lit.max.x + EDGE + w <= screen.max.x,
            Pos2::new(lit.max.x + EDGE, clamp_y(lit.min.y)),
        ),
        (
            lit.min.x - EDGE - w >= screen.min.x,
            Pos2::new(lit.min.x - EDGE - w, clamp_y(lit.min.y)),
        ),
        (
            lit.max.y + EDGE + h <= screen.max.y,
            Pos2::new(clamp_x(lit.min.x), lit.max.y + EDGE),
        ),
        (
            lit.min.y - EDGE - h >= screen.min.y,
            Pos2::new(clamp_x(lit.min.x), lit.min.y - EDGE - h),
        ),
    ];
    candidates
        .into_iter()
        .find(|(fits, _)| *fits)
        .map_or(Anchor::Center, |(_, pos)| Anchor::At(pos))
}
