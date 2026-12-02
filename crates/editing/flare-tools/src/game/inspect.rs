//! The component inspector's model: a component as named, typed fields, and the edit that
//! changes one of them. A field's value is the text `flare game set-component` takes, so the
//! panel, the command line and the MCP server all go through the same parser and the same checks.

use flare_commands::Command;
use flare_game::{Component, ComponentKind, EntityId, GameError, GameSpec, HookWhen, Key};

/// How a field is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A decimal number.
    Number,
    /// A whole number (a count, an order, an entity number).
    Whole,
    /// On or off.
    Toggle,
    /// One of a fixed list of words.
    Choice(&'static [&'static str]),
    /// Free text.
    Text,
}

/// One field of a component as the inspector shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: &'static str,
    pub value: String,
    pub kind: FieldKind,
}

const BODY_KINDS: &[&str] = &["static", "kinematic", "dynamic"];
const KEYS: &[&str] = &["left", "right", "up", "down", "space", "enter"];
const UI_KINDS: &[&str] = &[
    "button", "text", "image", "progress", "slider", "input", "panel",
];
const DESTROY: &[&str] = &["never", "visitor", "this"];

fn num(name: &'static str, value: f64) -> Field {
    Field {
        name,
        value: value.to_string(),
        kind: FieldKind::Number,
    }
}

fn whole(name: &'static str, value: impl ToString) -> Field {
    Field {
        name,
        value: value.to_string(),
        kind: FieldKind::Whole,
    }
}

fn toggle(name: &'static str, value: bool) -> Field {
    Field {
        name,
        value: value.to_string(),
        kind: FieldKind::Toggle,
    }
}

fn choice(name: &'static str, value: &str, of: &'static [&'static str]) -> Field {
    Field {
        name,
        value: value.to_owned(),
        kind: FieldKind::Choice(of),
    }
}

fn text(name: &'static str, value: &str) -> Field {
    Field {
        name,
        value: value.to_owned(),
        kind: FieldKind::Text,
    }
}

fn body_kind(kind: flare_game::BodyKind) -> &'static str {
    match kind {
        flare_game::BodyKind::Static => "static",
        flare_game::BodyKind::Kinematic => "kinematic",
        flare_game::BodyKind::Dynamic => "dynamic",
    }
}

/// The fields of `component`, in the order the inspector lists them. A field that is empty
/// (no sound, no camera bounds) is left out, which the parser reads as empty again.
#[must_use]
pub fn fields_of(component: &Component) -> Vec<Field> {
    match component {
        Component::Transform(t) => vec![
            num("x", t.x),
            num("y", t.y),
            num("rotation", t.rotation),
            num("scale_x", t.scale_x),
            num("scale_y", t.scale_y),
            num("pivot_x", t.pivot_x),
            num("pivot_y", t.pivot_y),
        ],
        Component::Sprite(s) => vec![
            whole("frames", s.frames),
            num("fps", s.fps),
            whole("frame", s.frame),
            toggle("loop", s.looping),
            toggle("visible", s.visible),
            num("alpha", s.alpha),
            whole("order", s.order),
        ],
        Component::Body(b) => vec![
            choice("kind", body_kind(b.kind), BODY_KINDS),
            num("width", b.width),
            num("height", b.height),
            num("vx", b.vx),
            num("vy", b.vy),
            whole("category", b.category),
            whole("mask", b.mask),
        ],
        Component::Control(c) => vec![
            choice("left", c.left.name(), KEYS),
            choice("right", c.right.name(), KEYS),
            choice("up", c.up.name(), KEYS),
            choice("down", c.down.name(), KEYS),
            num("speed", c.speed),
        ],
        Component::Camera(c) => {
            let mut out = vec![
                num("width", c.width),
                num("height", c.height),
                num("zoom", c.zoom),
                whole("follow", c.follow.map_or(0, EntityId::get)),
                num("lerp", c.lerp),
            ];
            if let Some(b) = c.bounds {
                out.push(text(
                    "bounds",
                    &format!("{},{},{},{}", b.x, b.y, b.width, b.height),
                ));
            }
            out
        }
        Component::Ui(u) => vec![
            choice("kind", u.kind.name(), UI_KINDS),
            num("width", u.width),
            num("height", u.height),
            text("text", &u.text),
            toggle("interactive", u.interactive),
        ],
        Component::Audio(a) => {
            let mut out = Vec::new();
            if let Some(sound) = a.sound {
                out.push(text("sound", &sound.as_uuid().to_string()));
            }
            out.push(toggle("loop", a.looping));
            out.push(toggle("play_on_start", a.play_on_start));
            out.push(num("volume", a.volume));
            out
        }
        Component::Particle(p) => vec![
            num("rate", p.rate),
            num("life", p.life),
            toggle("auto_play", p.auto_play),
        ],
        Component::Script(s) => vec![text("name", &s.name)],
        Component::Trigger(t) => vec![
            num("width", t.width),
            num("height", t.height),
            toggle("once", t.once),
        ],
        Component::Hook(h) => {
            let when = match &h.when {
                HookWhen::Trigger => "trigger".to_owned(),
                HookWhen::Action(name) => format!("action:{name}"),
            };
            let mut out = vec![text("when", &when)];
            if let Some(sound) = h.sound {
                out.push(text("sound", &sound.as_uuid().to_string()));
            }
            out.push(whole("spawn", h.spawn.map_or(0, EntityId::get)));
            out.push(toggle("follow", h.follow));
            out.push(choice("destroy", h.destroy.name(), DESTROY));
            out
        }
        Component::Actions(a) => vec![text("names", &a.names.join(","))],
    }
}

/// The component rebuilt from its fields: what the parser makes of them. The test of the
/// inspector is that this gives every component back unchanged.
pub fn from_fields(kind: ComponentKind, fields: &[Field]) -> Result<Component, GameError> {
    let pairs: Vec<(String, String)> = fields
        .iter()
        .map(|f| (f.name.to_owned(), f.value.clone()))
        .collect();
    Component::parse(kind.name(), &pairs)
}

/// Sets one field of `entity`'s component of `kind` to `value`. The field must be one the
/// component shows (an optional one such as `sound` is set by naming it); the whole component is
/// parsed again, so a bad value is refused with the parser's own reason and nothing changes.
pub fn set_field(
    spec: &GameSpec,
    entity: EntityId,
    kind: ComponentKind,
    name: &str,
    value: &str,
) -> Result<Vec<Command>, GameError> {
    let found = spec.entity(entity).ok_or(GameError::NoSuchEntity(entity))?;
    let component = found
        .component(kind)
        .ok_or(GameError::UnknownComponent(kind.name().to_owned()))?;
    let mut pairs: Vec<(String, String)> = fields_of(component)
        .into_iter()
        .map(|f| (f.name.to_owned(), f.value))
        .collect();
    match pairs.iter_mut().find(|(n, _)| n == name) {
        Some((_, v)) => value.clone_into(v),
        None => pairs.push((name.to_owned(), value.to_owned())),
    }
    super::set_component(entity, kind.name(), &pairs)
}

/// The words a choice field may take, for a surface that wants to list them without a field in
/// hand (the `kind` of a UI element, the keys).
#[must_use]
pub fn choices(kind: ComponentKind, name: &str) -> &'static [&'static str] {
    match (kind, name) {
        (ComponentKind::Body, "kind") => BODY_KINDS,
        (ComponentKind::Ui, "kind") => UI_KINDS,
        (ComponentKind::Hook, "destroy") => DESTROY,
        (ComponentKind::Control, "left" | "right" | "up" | "down") => KEYS,
        _ => &[],
    }
}

// The word lists above must be exactly what the parser accepts; this keeps them honest.
const _: () = assert!(KEYS.len() == Key::ALL.len());
const _: () = assert!(DESTROY.len() == 3);
const _: () = assert!(UI_KINDS.len() == 7);
