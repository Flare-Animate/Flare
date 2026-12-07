//! The scene view's model: where each entity is and how big, as a list a surface can draw and
//! hit-test, and the edit that moves one. Nothing here draws; the panel and the browser paint the
//! same boxes.

use flare_commands::Command;
use flare_core::SymbolId;
use flare_game::{
    BodyKind, Component, ComponentKind, EntityId, GameError, GameSpec, MAX_COORD, Transform, World,
};
use serde_json::{Value, json};

/// The box an entity with no size of its own is drawn as.
pub const MARKER_SIZE: f64 = 32.0;

/// What an item is, which decides how a surface paints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A dynamic, kinematic or static body.
    Body(BodyKind),
    /// A trigger zone.
    Zone,
    /// A camera's view.
    Camera,
    /// A user-interface element.
    Ui,
    /// An entity with a transform and no size: drawn as a small marker.
    Marker,
}

/// One entity as the scene view shows it: a box whose top-left is its position.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneItem {
    pub id: EntityId,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub role: Role,
    pub symbol: Option<SymbolId>,
    /// A control component moves it, so a run under keys moves it.
    pub controlled: bool,
}

impl SceneItem {
    /// Whether the point is inside the box.
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

fn size_and_role(entity: &flare_game::EntitySpec) -> (f64, f64, Role) {
    if let Some(Component::Body(body)) = entity.component(ComponentKind::Body) {
        return (body.width, body.height, Role::Body(body.kind));
    }
    if let Some(Component::Trigger(zone)) = entity.component(ComponentKind::Trigger) {
        return (zone.width, zone.height, Role::Zone);
    }
    if let Some(Component::Camera(camera)) = entity.component(ComponentKind::Camera) {
        return (camera.width, camera.height, Role::Camera);
    }
    if let Some(Component::Ui(ui)) = entity.component(ComponentKind::Ui) {
        return (ui.width, ui.height, Role::Ui);
    }
    (MARKER_SIZE, MARKER_SIZE, Role::Marker)
}

/// The entities that have a transform, in ID order, at the places the description puts them.
#[must_use]
pub fn items(spec: &GameSpec) -> Vec<SceneItem> {
    spec.entities()
        .filter_map(|entity| {
            let Some(Component::Transform(t)) = entity.component(ComponentKind::Transform) else {
                return None;
            };
            let (width, height, role) = size_and_role(entity);
            Some(SceneItem {
                id: entity.id(),
                name: entity.name().to_owned(),
                x: t.x,
                y: t.y,
                width,
                height,
                role,
                symbol: entity.symbol(),
                controlled: entity.component(ComponentKind::Control).is_some(),
            })
        })
        .collect()
}

/// The same items at the places a running world has moved them to. An entity the world no longer
/// holds (a hook destroyed it) is left out.
#[must_use]
pub fn live_items(spec: &GameSpec, world: &World) -> Vec<SceneItem> {
    items(spec)
        .into_iter()
        .filter_map(|mut item| {
            let (x, y) = world.position(item.id).ok()?;
            item.x = x;
            item.y = y;
            Some(item)
        })
        .collect()
}

/// The topmost item at the point: the last of the list that contains it, which is the one drawn
/// over the others.
#[must_use]
pub fn hit(items: &[SceneItem], x: f64, y: f64) -> Option<EntityId> {
    items
        .iter()
        .rev()
        .find(|item| item.contains(x, y))
        .map(|item| item.id)
}

/// Moves `entity` to `(x, y)`, keeping its rotation, scale and pivot. One command, so one undo
/// step; a place outside the coordinate limit, or an entity with no transform, is refused.
pub fn move_to(
    spec: &GameSpec,
    entity: EntityId,
    x: f64,
    y: f64,
) -> Result<Vec<Command>, GameError> {
    if !x.is_finite() || !y.is_finite() || x.abs() > MAX_COORD || y.abs() > MAX_COORD {
        return Err(GameError::BadInput(
            "a position must be a finite number inside the coordinate limit".to_owned(),
        ));
    }
    let found = spec.entity(entity).ok_or(GameError::NoSuchEntity(entity))?;
    let Some(Component::Transform(old)) = found.component(ComponentKind::Transform) else {
        return Err(GameError::MissingComponent {
            component: ComponentKind::Transform,
            needs: ComponentKind::Transform,
        });
    };
    Ok(vec![Command::SetGameComponent {
        entity,
        component: Component::Transform(Transform { x, y, ..*old }),
    }])
}

/// Sets the library symbol an entity draws, or clears it with `None`.
#[must_use]
pub fn set_symbol(entity: EntityId, symbol: Option<SymbolId>) -> Vec<Command> {
    vec![Command::SetGameEntitySymbol { entity, symbol }]
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::Body(BodyKind::Static) => "static body",
        Role::Body(BodyKind::Kinematic) => "kinematic body",
        Role::Body(BodyKind::Dynamic) => "dynamic body",
        Role::Zone => "zone",
        Role::Camera => "camera",
        Role::Ui => "ui",
        Role::Marker => "marker",
    }
}

/// The scene as JSON, one object per entity with a transform: its place, size and role.
#[must_use]
pub fn scene_json(spec: &GameSpec) -> Value {
    Value::Array(
        items(spec)
            .into_iter()
            .map(|item| {
                json!({
                    "entity": item.id,
                    "name": item.name,
                    "x": item.x,
                    "y": item.y,
                    "width": item.width,
                    "height": item.height,
                    "role": role_name(item.role),
                    "symbol": item.symbol.map(|s| s.as_uuid().to_string()),
                    "controlled": item.controlled,
                })
            })
            .collect(),
    )
}
