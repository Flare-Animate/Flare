//! The kinds of shader node, what each takes and gives, and the small helpers the edits and the
//! editor share. A node's inputs are the indices of other nodes.

use flare_core::ShaderNode;
use serde::{Deserialize, Serialize};

/// What a node gives, or what an input takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    Float,
    Color,
}

/// A kind of node, as a person or an agent names one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Constant,
    UvX,
    UvY,
    Time,
    SourceColor,
    Channel,
    Add,
    Multiply,
    Sin,
    Fract,
    #[serde(alias = "noise2d")]
    Noise2D,
    Color,
}

impl NodeKind {
    pub const ALL: [NodeKind; 12] = [
        Self::Constant,
        Self::UvX,
        Self::UvY,
        Self::Time,
        Self::SourceColor,
        Self::Channel,
        Self::Add,
        Self::Multiply,
        Self::Sin,
        Self::Fract,
        Self::Noise2D,
        Self::Color,
    ];

    /// The name the graph file and the commands use.
    pub fn name(self) -> &'static str {
        match self {
            Self::Constant => "constant",
            Self::UvX => "uv_x",
            Self::UvY => "uv_y",
            Self::Time => "time",
            Self::SourceColor => "source_color",
            Self::Channel => "channel",
            Self::Add => "add",
            Self::Multiply => "multiply",
            Self::Sin => "sin",
            Self::Fract => "fract",
            Self::Noise2D => "noise2_d",
            Self::Color => "color",
        }
    }

    /// The kind called `name`; `noise2d` is taken for `noise2_d`.
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|k| k.name() == name)
            .or((name == "noise2d").then_some(Self::Noise2D))
    }

    /// What each input takes, in order.
    pub fn inputs(self) -> &'static [ValueKind] {
        use ValueKind::{Color, Float};
        match self {
            Self::Constant | Self::UvX | Self::UvY | Self::Time | Self::SourceColor => &[],
            Self::Channel => &[Color],
            Self::Sin | Self::Fract => &[Float],
            Self::Add | Self::Multiply | Self::Noise2D => &[Float, Float],
            Self::Color => &[Float, Float, Float, Float],
        }
    }

    /// What the node gives.
    pub fn output(self) -> ValueKind {
        match self {
            Self::SourceColor | Self::Color => ValueKind::Color,
            _ => ValueKind::Float,
        }
    }
}

/// The kind of `node`.
pub fn kind_of(node: &ShaderNode) -> NodeKind {
    match node {
        ShaderNode::Constant(_) => NodeKind::Constant,
        ShaderNode::UvX => NodeKind::UvX,
        ShaderNode::UvY => NodeKind::UvY,
        ShaderNode::Time => NodeKind::Time,
        ShaderNode::SourceColor => NodeKind::SourceColor,
        ShaderNode::Channel(..) => NodeKind::Channel,
        ShaderNode::Add(..) => NodeKind::Add,
        ShaderNode::Multiply(..) => NodeKind::Multiply,
        ShaderNode::Sin(_) => NodeKind::Sin,
        ShaderNode::Fract(_) => NodeKind::Fract,
        ShaderNode::Noise2D(..) => NodeKind::Noise2D,
        ShaderNode::Color(_) => NodeKind::Color,
    }
}

/// The nodes `node` reads, in input order.
pub fn inputs_of(node: &ShaderNode) -> Vec<usize> {
    match node {
        ShaderNode::Constant(_)
        | ShaderNode::UvX
        | ShaderNode::UvY
        | ShaderNode::Time
        | ShaderNode::SourceColor => Vec::new(),
        ShaderNode::Channel(a, _) | ShaderNode::Sin(a) | ShaderNode::Fract(a) => vec![*a],
        ShaderNode::Add(a, b) | ShaderNode::Multiply(a, b) | ShaderNode::Noise2D(a, b) => {
            vec![*a, *b]
        }
        ShaderNode::Color(c) => c.to_vec(),
    }
}

/// `node` with every input run through `map`.
pub fn map_inputs(node: &ShaderNode, mut map: impl FnMut(usize) -> usize) -> ShaderNode {
    match node {
        ShaderNode::Channel(a, c) => ShaderNode::Channel(map(*a), *c),
        ShaderNode::Sin(a) => ShaderNode::Sin(map(*a)),
        ShaderNode::Fract(a) => ShaderNode::Fract(map(*a)),
        ShaderNode::Add(a, b) => ShaderNode::Add(map(*a), map(*b)),
        ShaderNode::Multiply(a, b) => ShaderNode::Multiply(map(*a), map(*b)),
        ShaderNode::Noise2D(a, b) => ShaderNode::Noise2D(map(*a), map(*b)),
        ShaderNode::Color(c) => ShaderNode::Color(c.map(map)),
        other => other.clone(),
    }
}

/// `node` with input `slot` reading node `source`; `None` when it has no such input.
pub fn with_input(node: &ShaderNode, slot: usize, source: usize) -> Option<ShaderNode> {
    if slot >= inputs_of(node).len() {
        return None;
    }
    let mut at = 0;
    Some(map_inputs(node, |old| {
        let new = if at == slot { source } else { old };
        at += 1;
        new
    }))
}
