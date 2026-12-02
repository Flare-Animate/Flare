//! Ready-made entities: what a person adds to a scene first (a player, a platform, a ball, a coin,
//! a zone, a camera). A template is only a set of components in one batch, so it is validated
//! and undone like any other edit, and the command line and the MCP server add the same ones.

use flare_commands::Command;
use flare_document::Document;
use flare_game::{
    Body, BodyKind, Camera, Component, Control, DestroyWho, EntityId, EntitySpec, GameError,
    GameSpec, Hook, Transform, Trigger,
};

/// A kind of ready-made entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    /// Just a place: a transform and nothing else.
    Empty,
    /// A kinematic body the arrow keys move.
    Player,
    /// A static body.
    Platform,
    /// A dynamic body that gravity pulls.
    Ball,
    /// A zone that removes itself when something enters it.
    Coin,
    /// A zone with nothing attached yet.
    Zone,
    /// A camera.
    Camera,
}

impl Template {
    pub const ALL: [Template; 7] = [
        Template::Empty,
        Template::Player,
        Template::Platform,
        Template::Ball,
        Template::Coin,
        Template::Zone,
        Template::Camera,
    ];

    /// The name the command line and MCP use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Template::Empty => "empty",
            Template::Player => "player",
            Template::Platform => "platform",
            Template::Ball => "ball",
            Template::Coin => "coin",
            Template::Zone => "zone",
            Template::Camera => "camera",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == text)
    }

    fn components(self, x: f64, y: f64) -> Vec<Component> {
        let at = Component::Transform(Transform {
            x,
            y,
            ..Transform::default()
        });
        let body = |kind, width, height| {
            Component::Body(Body {
                kind,
                width,
                height,
                ..Body::default()
            })
        };
        match self {
            Template::Empty => vec![at],
            Template::Player => vec![
                at,
                body(BodyKind::Kinematic, 32.0, 48.0),
                Component::Control(Control::default()),
            ],
            Template::Platform => vec![at, body(BodyKind::Static, 160.0, 24.0)],
            Template::Ball => vec![at, body(BodyKind::Dynamic, 24.0, 24.0)],
            Template::Coin => vec![
                at,
                Component::Trigger(Trigger {
                    width: 20.0,
                    height: 20.0,
                    once: true,
                }),
                Component::Hook(Hook {
                    destroy: DestroyWho::This,
                    ..Hook::default()
                }),
            ],
            Template::Zone => vec![
                at,
                Component::Trigger(Trigger {
                    width: 96.0,
                    height: 96.0,
                    once: false,
                }),
            ],
            Template::Camera => vec![at, Component::Camera(Camera::default())],
        }
    }
}

/// Adds an entity named `name` made from `template` at `(x, y)`, optionally drawing `symbol`,
/// all in one batch. Returns its ID with the batch. A place outside the coordinate limit is
/// refused with the rest of the description's checks, when the batch is applied.
pub fn add_from_template(
    document: &Document,
    template: Template,
    name: &str,
    x: f64,
    y: f64,
    symbol: Option<flare_core::SymbolId>,
) -> Result<(EntityId, Vec<Command>), GameError> {
    let id = document
        .game()
        .cloned()
        .unwrap_or_else(GameSpec::new)
        .next_id()?;
    let entity = EntitySpec::new(id, name)?.with_symbol(symbol);
    let mut commands = vec![Command::AddGameEntity(entity)];
    commands.extend(template.components(x, y).into_iter().map(|component| {
        Command::SetGameComponent {
            entity: id,
            component,
        }
    }));
    Ok((id, commands))
}
