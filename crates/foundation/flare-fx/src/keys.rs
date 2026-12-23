//! Keyframes on an effect's settings, so a blur can grow or a color shift over the frames: each
//! setting can hold a value at chosen scene frames, and between two of them it runs straight
//! from one to the next (a count, such as snowflakes, in whole steps). Before the first key the
//! first holds, after the last the last. A setting with no keys keeps its one value.

use flare_core::Rgba8;

use crate::{EffectGraph, FxError, Node, NodeId, ParamSpec, Unit, Value};

/// Most keys one setting holds.
pub const MAX_KEYS: usize = 1000;

/// A setting's value at a scene frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub frame: u32,
    pub value: Value,
}

/// `a` towards `b` by `t` (0 to 1): numbers straight, a count rounded, colors channel by channel.
fn between(a: Value, b: Value, t: f32, spec: &ParamSpec) -> Value {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let value = a + (b - a) * t;
            let count = matches!(
                spec.kind,
                crate::ParamKind::Number {
                    unit: Unit::Count,
                    ..
                }
            );
            Value::Number(if count { value.round() } else { value })
        }
        (Value::Color(a), Value::Color(b)) => {
            let mix = |x: u8, y: u8| {
                (f32::from(x) + (f32::from(y) - f32::from(x)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            Value::Color(Rgba8::new(
                mix(a.r, b.r),
                mix(a.g, b.g),
                mix(a.b, b.b),
                mix(a.a, b.a),
            ))
        }
        _ => a,
    }
}

/// The value `keys` (sorted by frame, at least one) give at `frame`.
fn value_of(keys: &[Key], frame: u32, spec: &ParamSpec) -> Option<Value> {
    let after = keys.partition_point(|k| k.frame <= frame);
    let (before, next) = (after.checked_sub(1).map(|i| keys[i]), keys.get(after));
    match (before, next) {
        (Some(a), Some(b)) => {
            let t = (frame - a.frame) as f32 / (b.frame - a.frame).max(1) as f32;
            Some(between(a.value, b.value, t, spec))
        }
        (Some(a), None) => Some(a.value),
        (None, Some(b)) => Some(b.value),
        (None, None) => None,
    }
}

/// Checks one setting's keys: few enough, in frame order with no frame twice, values it takes.
pub(crate) fn check(keys: &[Key], spec: &ParamSpec, node: u32) -> Result<(), FxError> {
    if keys.len() > MAX_KEYS {
        return Err(FxError::TooManyKeys(MAX_KEYS));
    }
    if keys.windows(2).any(|pair| pair[0].frame >= pair[1].frame) {
        return Err(FxError::WrongValues(node));
    }
    for key in keys {
        if key.value.checked(spec)? != key.value {
            return Err(FxError::WrongValues(node));
        }
    }
    Ok(())
}

impl Node {
    /// The keys of the setting at `index`, in frame order; empty when it is not animated.
    pub fn keys(&self, index: usize) -> &[Key] {
        self.key_lists().get(index).map_or(&[], Vec::as_slice)
    }

    /// Whether any setting of the node is animated.
    pub fn is_keyed(&self) -> bool {
        self.key_lists().iter().any(|k| !k.is_empty())
    }

    /// The setting at `index` at scene `frame`: from its keys when it has any.
    pub fn value_at(&self, index: usize, frame: u32) -> Option<Value> {
        let spec = self.kind().params().get(index)?;
        value_of(self.keys(index), frame, spec).or_else(|| self.values().get(index).copied())
    }

    /// The node as it is at scene `frame`: every animated setting at its value there.
    pub fn at_frame(&self, frame: u32) -> Node {
        if !self.is_keyed() {
            return self.clone();
        }
        let mut node = self.clone();
        for index in 0..self.values().len() {
            if let Some(value) = self.value_at(index, frame) {
                node.set_value(index, value);
            }
        }
        node
    }

    /// Every value the setting at `index` takes at a key, or its one value: what the most an
    /// effect reaches is found from.
    pub(crate) fn every_value(&self, index: usize) -> impl Iterator<Item = Value> + '_ {
        let keys = self.keys(index);
        let own = keys.is_empty().then(|| self.values().get(index).copied());
        keys.iter().map(|k| k.value).chain(own.flatten())
    }
}

impl EffectGraph {
    fn param_of(&self, id: NodeId, name: &str) -> Result<(usize, ParamSpec), FxError> {
        let kind = self.node(id).ok_or(FxError::NoSuchNode(id.get()))?.kind();
        kind.param(name)
            .map(|(index, spec)| (index, *spec))
            .ok_or_else(|| FxError::UnknownParam {
                kind: kind.name(),
                name: name.to_owned(),
                list: kind.param_list(),
            })
    }

    fn with_keys_of(
        &self,
        id: NodeId,
        index: usize,
        edit: impl FnOnce(&mut Vec<Key>),
    ) -> Result<Self, FxError> {
        let mut nodes = self.clone().into_nodes();
        if let Some(node) = nodes.iter_mut().find(|n| n.id() == id) {
            node.edit_keys(index, edit);
        }
        Self::from_nodes(nodes)
    }

    /// Sets a key on the setting `name` of node `id`: `value` at scene `frame`, replacing a key
    /// already there. The setting is animated from then on.
    pub fn set_key(
        &self,
        id: NodeId,
        name: &str,
        frame: u32,
        value: Value,
    ) -> Result<Self, FxError> {
        let (index, spec) = self.param_of(id, name)?;
        let value = value.checked(&spec)?;
        self.with_keys_of(id, index, |keys| {
            match keys.binary_search_by_key(&frame, |k| k.frame) {
                Ok(at) => keys[at].value = value,
                Err(at) => keys.insert(at, Key { frame, value }),
            }
        })
    }

    /// Takes away the key at scene `frame` of the setting `name` of node `id`. With the last key
    /// gone the setting keeps the value it had at that key, no longer animated.
    pub fn remove_key(&self, id: NodeId, name: &str, frame: u32) -> Result<Self, FxError> {
        let (index, _) = self.param_of(id, name)?;
        let node = self.node(id).ok_or(FxError::NoSuchNode(id.get()))?;
        let keys = node.keys(index);
        let Some(gone) = keys.iter().find(|k| k.frame == frame).copied() else {
            return Err(FxError::NoSuchKey {
                name: name.to_owned(),
                frame,
            });
        };
        let last = keys.len() == 1;
        let mut nodes = self.clone().into_nodes();
        if let Some(node) = nodes.iter_mut().find(|n| n.id() == id) {
            node.edit_keys(index, |keys| keys.retain(|k| k.frame != frame));
            if last {
                node.set_value(index, gone.value);
            }
        }
        Self::from_nodes(nodes)
    }

    /// Sets keys at scene `frame` on settings of node `id` from `name=value` text, all or none.
    pub fn set_key_fields(
        &self,
        id: NodeId,
        frame: u32,
        fields: &[(String, String)],
    ) -> Result<Self, FxError> {
        if fields.len() > crate::graph_edit::MAX_FIELDS {
            return Err(FxError::TooManyFields(crate::graph_edit::MAX_FIELDS));
        }
        let mut graph = self.clone();
        for (name, text) in fields {
            let (_, spec) = self.param_of(id, name)?;
            let value = crate::fields::value_from_text(&spec, text)?;
            graph = graph.set_key(id, name, frame, value)?;
        }
        Ok(graph)
    }

    /// Sets the setting `name` of node `id` as it should be at scene `frame`: a key there when
    /// the setting is animated, its one value when it is not. What a change in a panel does.
    pub fn set_value_at(
        &self,
        id: NodeId,
        name: &str,
        frame: u32,
        value: Value,
    ) -> Result<Self, FxError> {
        let (index, _) = self.param_of(id, name)?;
        let keyed = self.node(id).is_some_and(|n| !n.keys(index).is_empty());
        if keyed {
            self.set_key(id, name, frame, value)
        } else {
            self.set_value(id, name, value)
        }
    }
}
