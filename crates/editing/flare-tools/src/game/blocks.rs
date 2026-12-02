//! The event sheet: what the game reacts to and what it does then, read from the components as
//! Scratch- and GDevelop-style blocks, and the edit that adds one. A block is a view of a hook,
//! a control or an auto-playing component, so there is no second model to keep in step.

use flare_commands::Command;
use flare_core::SoundId;
use flare_document::Document;
use flare_game::{
    Component, ComponentKind, DestroyWho, EntityId, GameError, GameSpec, Hook, HookWhen, Key,
    Trigger,
};
use serde_json::{Value, json};

/// What starts a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockWhen {
    /// The game starts.
    Start,
    /// A body enters the owner's zone.
    ZoneEntered,
    /// A named action is pressed.
    Action(String),
    /// A key is held (the owner's control).
    Key(Key),
}

/// What a block does.
#[derive(Debug, Clone, PartialEq)]
pub enum BlockDo {
    PlaySound(Option<SoundId>),
    Spawn(EntityId),
    CameraFollows,
    Destroy(DestroyWho),
    Emit,
    /// Moves the owner's body at a speed, in pixels per second, towards the key's direction.
    Move(f64),
}

/// One "when this, do that" block, owned by an entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub owner: EntityId,
    pub when: BlockWhen,
    pub does: Vec<BlockDo>,
}

/// Every block of the game, owners in ID order.
#[must_use]
pub fn blocks(spec: &GameSpec) -> Vec<Block> {
    let mut out = Vec::new();
    for entity in spec.entities() {
        let owner = entity.id();
        for component in entity.components() {
            match component {
                Component::Hook(hook) => {
                    let mut does = Vec::new();
                    if hook.sound.is_some() {
                        does.push(BlockDo::PlaySound(hook.sound));
                    }
                    if let Some(target) = hook.spawn {
                        does.push(BlockDo::Spawn(target));
                    }
                    if hook.follow {
                        does.push(BlockDo::CameraFollows);
                    }
                    if hook.destroy != DestroyWho::Never {
                        does.push(BlockDo::Destroy(hook.destroy));
                    }
                    let when = match &hook.when {
                        HookWhen::Trigger => BlockWhen::ZoneEntered,
                        HookWhen::Action(name) => BlockWhen::Action(name.clone()),
                    };
                    out.push(Block { owner, when, does });
                }
                Component::Control(control) => {
                    for key in [control.left, control.right, control.up, control.down] {
                        out.push(Block {
                            owner,
                            when: BlockWhen::Key(key),
                            does: vec![BlockDo::Move(control.speed)],
                        });
                    }
                }
                Component::Audio(audio) if audio.play_on_start => out.push(Block {
                    owner,
                    when: BlockWhen::Start,
                    does: vec![BlockDo::PlaySound(audio.sound)],
                }),
                Component::Particle(particle) if particle.auto_play => out.push(Block {
                    owner,
                    when: BlockWhen::Start,
                    does: vec![BlockDo::Emit],
                }),
                _ => {}
            }
        }
    }
    out
}

/// Gives `entity` a block: when `when` happens (`zone` or `action:<name>`), destroy `destroy`
/// (`never`, `visitor` or `this`) and optionally hand the camera to the visitor. A block that
/// waits for the zone gets a default zone first when the entity has none, in the same batch, so
/// the whole thing is one undo step.
pub fn add_block(
    document: &Document,
    entity: EntityId,
    when: &str,
    destroy: &str,
    follow: bool,
) -> Result<Vec<Command>, GameError> {
    let spec = document.game().ok_or(GameError::NoSuchEntity(entity))?;
    let found = spec.entity(entity).ok_or(GameError::NoSuchEntity(entity))?;
    let when = match when.strip_prefix("action:") {
        Some(name) => HookWhen::Action(name.to_owned()),
        None if when == "zone" => HookWhen::Trigger,
        None => {
            return Err(GameError::BadInput(format!(
                "a block starts on `zone` or `action:<name>`, not `{when}`"
            )));
        }
    };
    let destroy = DestroyWho::parse(destroy)
        .ok_or_else(|| GameError::BadInput(format!("unknown destroy `{destroy}`")))?;
    let mut commands = Vec::new();
    if matches!(when, HookWhen::Trigger) && found.component(ComponentKind::Trigger).is_none() {
        commands.push(Command::SetGameComponent {
            entity,
            component: Component::Trigger(Trigger::default()),
        });
    }
    let hook = Hook {
        when,
        follow,
        destroy,
        ..Hook::default()
    };
    commands.push(Command::SetGameComponent {
        entity,
        component: Component::Hook(hook),
    });
    Ok(commands)
}

fn when_json(when: &BlockWhen) -> Value {
    match when {
        BlockWhen::Start => json!("start"),
        BlockWhen::ZoneEntered => json!("zone"),
        BlockWhen::Action(name) => json!(format!("action:{name}")),
        BlockWhen::Key(key) => json!(format!("key:{}", key.name())),
    }
}

fn does_json(does: &BlockDo) -> Value {
    match does {
        BlockDo::PlaySound(sound) => {
            json!({ "do": "sound", "sound": sound.map(|s| s.as_uuid().to_string()) })
        }
        BlockDo::Spawn(entity) => json!({ "do": "spawn", "entity": entity }),
        BlockDo::CameraFollows => json!({ "do": "camera-follows" }),
        BlockDo::Destroy(who) => json!({ "do": "destroy", "who": who.name() }),
        BlockDo::Emit => json!({ "do": "emit" }),
        BlockDo::Move(speed) => json!({ "do": "move", "speed": speed }),
    }
}

/// The event sheet as JSON: each block's owner, what starts it and what it does.
#[must_use]
pub fn blocks_json(spec: &GameSpec) -> Value {
    Value::Array(
        blocks(spec)
            .iter()
            .map(|block| {
                json!({
                    "owner": block.owner,
                    "when": when_json(&block.when),
                    "does": block.does.iter().map(does_json).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}
