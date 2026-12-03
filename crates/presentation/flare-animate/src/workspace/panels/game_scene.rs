//! The Game panel's scene view: the entities as boxes (or their library pictures) on a grid, the
//! chosen one with move arrows, dragged to move it as one undo step; while the game plays, the
//! boxes are where the live run has put them. Scrolling zooms and dragging the background pans.

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use flare_core::SymbolId;
use flare_game::BodyKind;
use flare_tools::game::{self as model, Role, SceneItem};
use flare_ui::theme;

use super::game::{Axis, Drag, MAX_TEXTURES};
use crate::workspace::Workspace;

const GRID: f32 = 32.0;
/// How far the move arrows reach from the chosen box's corner, in points.
const ARROW: f32 = 30.0;
/// How near the pointer must be to an arrow's tip to take it, in points.
const GRAB: f32 = 9.0;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 4.0;
/// The size a library picture is drawn at before the view's zoom, in points.
const TEXTURE_BOX: f32 = 96.0;

const AXIS_X: Color32 = Color32::from_rgb(225, 85, 85);
const AXIS_Y: Color32 = Color32::from_rgb(90, 200, 110);

fn role_color(role: Role) -> Color32 {
    match role {
        Role::Body(BodyKind::Dynamic) => theme::accent(),
        Role::Body(BodyKind::Kinematic) => Color32::from_rgb(80, 165, 120),
        Role::Body(BodyKind::Static) => theme::text_disabled(),
        Role::Zone => theme::warning(),
        Role::Camera => theme::text_strong(),
        Role::Ui => theme::text_dim(),
        Role::Marker => theme::accent(),
    }
}

impl Workspace {
    /// A texture of a library symbol for the scene view, redrawn when the project changes.
    pub(super) fn game_texture(
        &mut self,
        ctx: &egui::Context,
        symbol: SymbolId,
    ) -> Option<egui::TextureId> {
        let revision = self.session.revision();
        if let Some((at, handle)) = self.game.textures.get(&symbol)
            && *at == revision
        {
            return Some(handle.id());
        }
        if self.game.textures.len() >= MAX_TEXTURES {
            self.game.textures.clear();
        }
        let handle = self.render_symbol_texture(ctx, symbol, TEXTURE_BOX, "game-symbol")?;
        let id = handle.id();
        self.game.textures.insert(symbol, (revision, handle));
        Some(id)
    }

    /// The items to draw: the live run's, or the description's with a drag in progress applied.
    fn game_scene_items(&self) -> Vec<SceneItem> {
        let mut items = match &self.game.live {
            Some(run) => run.items(),
            None => self.document().game().map(model::items).unwrap_or_default(),
        };
        if let Some(drag) = self.game.drag
            && let Some(item) = items.iter_mut().find(|i| i.id == drag.entity)
        {
            item.x = drag.to.0.round();
            item.y = drag.to.1.round();
        }
        items
    }

    pub(crate) fn game_scene(&mut self, ui: &mut Ui, height: f32) {
        let size = vec2(ui.available_width(), height.max(120.0));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, theme::field());
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.game.zoom =
                    (self.game.zoom * (1.0 + scroll * 0.002)).clamp(MIN_ZOOM, MAX_ZOOM);
            }
        }
        let (zoom, origin) = (self.game.zoom, rect.min + self.game.pan);
        let to_screen =
            |x: f64, y: f64| pos2(origin.x + x as f32 * zoom, origin.y + y as f32 * zoom);
        let to_world = |p: Pos2| {
            (
                (p.x - origin.x) as f64 / f64::from(zoom),
                (p.y - origin.y) as f64 / f64::from(zoom),
            )
        };
        paint_grid(&painter, rect, origin, zoom);

        let items = self.game_scene_items();
        let editing = self.game.live.is_none();
        let selected = self.game.selected;
        if items.is_empty() {
            let galley = painter.layout(
                tr!(self, "game-scene-empty"),
                FontId::proportional(13.0),
                theme::text_dim(),
                rect.width() - 24.0,
            );
            let at = rect.center() - galley.size() / 2.0;
            painter.galley(at, galley, theme::text_dim());
        }
        let ctx = ui.ctx().clone();
        for item in &items {
            let top_left = to_screen(item.x, item.y);
            let boxed = Rect::from_min_size(
                top_left,
                vec2(item.width as f32 * zoom, item.height as f32 * zoom),
            );
            let color = role_color(item.role);
            let texture = item.symbol.and_then(|s| self.game_texture(&ctx, s));
            paint_item(&painter, item, boxed, color, texture);
            if selected == Some(item.id) {
                painter.rect_stroke(
                    boxed.expand(2.0),
                    2.0,
                    Stroke::new(2.0, theme::accent()),
                    StrokeKind::Outside,
                );
            }
        }
        if editing && let Some(item) = items.iter().find(|i| Some(i.id) == selected) {
            paint_arrows(&painter, to_screen(item.x, item.y));
        }
        let hint = painter.layout(
            tr!(self, "game-scene-hint"),
            FontId::proportional(10.0),
            theme::text_disabled(),
            rect.width() - 12.0,
        );
        let at = rect.left_bottom() + vec2(6.0, -4.0 - hint.size().y);
        painter.galley(at, hint, theme::text_disabled());

        if editing {
            self.game_scene_pointer(&response, &items, &to_world, origin, zoom);
        } else if response.dragged() {
            self.game.pan += response.drag_delta();
        }
    }

    fn game_scene_pointer(
        &mut self,
        response: &egui::Response,
        items: &[SceneItem],
        to_world: &dyn Fn(Pos2) -> (f64, f64),
        origin: Pos2,
        zoom: f32,
    ) {
        let pointer = response.interact_pointer_pos();
        if response.drag_started()
            && let Some(p) = pointer
        {
            let (wx, wy) = to_world(p);
            let grabbed = self.game.selected.and_then(|id| {
                let item = items.iter().find(|i| i.id == id)?;
                let corner = pos2(
                    origin.x + item.x as f32 * zoom,
                    origin.y + item.y as f32 * zoom,
                );
                arrow_at(corner, p).map(|axis| (id, item.x, item.y, Some(axis)))
            });
            let picked = grabbed.or_else(|| {
                let id = model::hit(items, wx, wy)?;
                let item = items.iter().find(|i| i.id == id)?;
                Some((id, item.x, item.y, None))
            });
            match picked {
                Some((entity, x, y, axis)) => {
                    self.game.selected = Some(entity);
                    self.game.drag = Some(Drag {
                        entity,
                        axis,
                        from: (x, y),
                        to: (x, y),
                    });
                }
                None => self.game.drag = None,
            }
        }
        if response.dragged() {
            let delta = response.drag_delta();
            match self.game.drag.as_mut() {
                Some(drag) => {
                    let (dx, dy) = (f64::from(delta.x / zoom), f64::from(delta.y / zoom));
                    if drag.axis != Some(Axis::Y) {
                        drag.to.0 += dx;
                    }
                    if drag.axis != Some(Axis::X) {
                        drag.to.1 += dy;
                    }
                }
                None => self.game.pan += delta,
            }
        }
        if response.drag_stopped()
            && let Some(drag) = self.game.drag.take()
            && drag.to != drag.from
        {
            self.game_move(drag.entity, drag.to.0.round(), drag.to.1.round());
        }
        if response.clicked()
            && let Some(p) = pointer
        {
            let (wx, wy) = to_world(p);
            self.game.selected = model::hit(items, wx, wy);
        }
    }
}

/// Which arrow of the chosen box, if either, the point is on the tip of.
fn arrow_at(corner: Pos2, p: Pos2) -> Option<Axis> {
    if (corner + vec2(ARROW, 0.0)).distance(p) <= GRAB {
        Some(Axis::X)
    } else if (corner + vec2(0.0, ARROW)).distance(p) <= GRAB {
        Some(Axis::Y)
    } else {
        None
    }
}

fn paint_grid(painter: &egui::Painter, rect: Rect, origin: Pos2, zoom: f32) {
    let step = GRID * zoom;
    if step < 8.0 {
        return;
    }
    let line = Stroke::new(1.0, theme::border().gamma_multiply(0.45));
    let mut x = origin.x - ((origin.x - rect.min.x) / step).ceil() * step;
    while x <= rect.max.x {
        painter.vline(x, rect.y_range(), line);
        x += step;
    }
    let mut y = origin.y - ((origin.y - rect.min.y) / step).ceil() * step;
    while y <= rect.max.y {
        painter.hline(rect.x_range(), y, line);
        y += step;
    }
    let axis = Stroke::new(1.0, theme::border());
    painter.vline(origin.x, rect.y_range(), axis);
    painter.hline(rect.x_range(), origin.y, axis);
}

fn paint_item(
    painter: &egui::Painter,
    item: &SceneItem,
    boxed: Rect,
    color: Color32,
    texture: Option<egui::TextureId>,
) {
    match item.role {
        Role::Camera => {
            painter.rect_stroke(boxed, 2.0, Stroke::new(1.5, color), StrokeKind::Inside);
        }
        Role::Zone => {
            painter.rect_filled(boxed, 2.0, color.gamma_multiply(0.18));
            painter.rect_stroke(boxed, 2.0, Stroke::new(1.0, color), StrokeKind::Inside);
        }
        Role::Marker => {
            painter.circle_filled(boxed.center(), (boxed.width() * 0.2).max(3.0), color);
        }
        _ => {
            painter.rect_filled(boxed, 3.0, color.gamma_multiply(0.45));
            painter.rect_stroke(boxed, 3.0, Stroke::new(1.0, color), StrokeKind::Inside);
        }
    }
    if let Some(texture) = texture {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(texture, boxed.shrink(1.0), uv, Color32::WHITE);
    }
    let label = painter.layout_no_wrap(
        item.name.clone(),
        FontId::proportional(10.0),
        theme::text_strong(),
    );
    painter.galley(
        boxed.left_top() + vec2(3.0, 2.0),
        label,
        theme::text_strong(),
    );
    if item.controlled {
        painter.circle_filled(
            boxed.right_top() + vec2(-6.0, 6.0),
            3.0,
            theme::text_strong(),
        );
    }
}

fn paint_arrows(painter: &egui::Painter, corner: Pos2) {
    for (end, color) in [
        (corner + vec2(ARROW, 0.0), AXIS_X),
        (corner + vec2(0.0, ARROW), AXIS_Y),
    ] {
        painter.line_segment([corner, end], Stroke::new(2.0, color));
        painter.circle_filled(end, 5.0, color);
    }
    painter.circle_filled(corner, 3.5, theme::text_strong());
}
