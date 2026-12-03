//! Editing a shader graph as a node graph: add a node, set a number, connect an input to another
//! node, take a node out, choose the output. The node editor, `flare shader edit` and the MCP
//! server's `edit_shader_graph` all make their changes here, so each batch is checked the same
//! way and is one undo step.
//!
//! A graph is stored as a list in which every node reads only earlier ones. Edits work on the
//! nodes without that rule, by number, so a connection can run from a later node to an earlier
//! one and a loop can be tried; the result is then put in an order where every node follows what
//! it reads (keeping the old order wherever that holds), or refused when it has a loop or a
//! type that does not fit. A batch is all or nothing.

mod node;
mod report;

use flare_core::{MAX_SHADER_NODES, ShaderGraph, ShaderGraphError, ShaderNode};
use serde::Deserialize;
use thiserror::Error;

pub use node::{NodeKind, ValueKind, inputs_of, kind_of};
pub use report::{catalog, describe, edit_report};

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// One change to a graph. The nodes are the graph's numbers, and the numbers a batch makes (a
/// node added is the next number) hold through the batch; the finished graph may number its
/// nodes differently, see [`Edited::map`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "edit", rename_all = "snake_case")]
pub enum ShaderEdit {
    /// Adds a node of `op`. An input not given in `inputs` reads a node made for it: a constant
    /// 0 where a number is read, the source color where a color is.
    AddNode {
        op: NodeKind,
        #[serde(default)]
        inputs: Vec<usize>,
        /// The number of a constant; 0 when not given.
        #[serde(default)]
        value: Option<f32>,
        /// The channel a channel node reads: 0 red, 1 green, 2 blue, 3 alpha.
        #[serde(default)]
        channel: Option<u8>,
    },
    /// Sets the number of a constant node.
    SetValue { node: usize, value: f32 },
    /// Sets the channel (0 to 3) a channel node reads.
    SetChannel { node: usize, channel: u8 },
    /// Makes input `slot` of `node` read `source`.
    Connect {
        node: usize,
        slot: usize,
        source: usize,
    },
    /// Takes `node` out; what read it reads a fresh constant 0 (or the source color) instead.
    RemoveNode { node: usize },
    /// Makes `node`, which gives a color, the graph's output.
    SetOutput { node: usize },
    /// Takes out every node that does not lead to the output.
    Prune,
}

/// Why a batch of edits was refused. The numbers are those of the graph the batch started from,
/// plus the nodes it added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ShaderEditError {
    #[error("there is no node {0}")]
    NoSuchNode(usize),
    #[error("{op} has {count} inputs; there is no input {slot}")]
    NoSuchInput {
        op: &'static str,
        count: usize,
        slot: usize,
    },
    #[error("{op} takes {count} inputs, not {given}")]
    WrongInputCount {
        op: &'static str,
        count: usize,
        given: usize,
    },
    #[error("input {slot} of node {node} takes a {wants}, but node {given} gives a {gives}")]
    WrongType {
        node: usize,
        slot: usize,
        given: usize,
        wants: &'static str,
        gives: &'static str,
    },
    #[error("node {node} cannot read node {given}: that would make a loop")]
    Loop { node: usize, given: usize },
    #[error("node {0} is not a constant")]
    NotAConstant(usize),
    #[error("node {0} is not a channel node")]
    NotAChannel(usize),
    #[error("a channel is 0 (red), 1 (green), 2 (blue) or 3 (alpha), not {0}")]
    BadChannel(u8),
    #[error("a number in a shader must be finite")]
    NotFinite,
    #[error("node {0} does not give a color, so it cannot be the output")]
    OutputNotColor(usize),
    #[error("the output node cannot be taken out; choose another output first")]
    RemoveOutput,
    #[error("a shader graph holds at most {MAX_SHADER_NODES} nodes")]
    TooManyNodes,
    #[error(transparent)]
    Graph(#[from] ShaderGraphError),
}

/// The graph an edit batch made.
#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    pub graph: ShaderGraph,
    /// The number each node of the batch's numbering has in `graph`; `None` for one taken out.
    /// The batch's numbering is the old graph's, then the nodes it added in order.
    pub map: Vec<Option<usize>>,
    /// The numbers in `graph` of the nodes the batch added with `AddNode`, in order (not the
    /// constants made for their inputs).
    pub added: Vec<usize>,
}

/// A graph of nodes in the batch's numbering: gaps are nodes taken out.
struct Loose {
    nodes: Vec<Option<ShaderNode>>,
    output: usize,
    added: Vec<usize>,
}

impl Loose {
    fn node(&self, at: usize) -> Result<&ShaderNode, ShaderEditError> {
        self.nodes
            .get(at)
            .and_then(Option::as_ref)
            .ok_or(ShaderEditError::NoSuchNode(at))
    }

    fn push(&mut self, node: ShaderNode) -> Result<usize, ShaderEditError> {
        if self.nodes.len() >= MAX_SHADER_NODES {
            return Err(ShaderEditError::TooManyNodes);
        }
        self.nodes.push(Some(node));
        Ok(self.nodes.len() - 1)
    }

    fn gives(&self, at: usize) -> Result<ValueKind, ShaderEditError> {
        Ok(kind_of(self.node(at)?).output())
    }

    /// Whether `from` reads `target`, directly or through other nodes.
    fn reads(&self, from: usize, target: usize) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![from];
        while let Some(at) = stack.pop() {
            if at == target {
                return true;
            }
            if std::mem::replace(&mut seen[at], true) {
                continue;
            }
            if let Some(Some(node)) = self.nodes.get(at) {
                stack.extend(inputs_of(node).into_iter().filter(|i| *i < seen.len()));
            }
        }
        false
    }

    /// A new node for an input of `wants` to read: a constant 0, or the source color.
    fn default_for(&mut self, wants: ValueKind) -> Result<usize, ShaderEditError> {
        self.push(match wants {
            ValueKind::Float => ShaderNode::Constant(0.0),
            ValueKind::Color => ShaderNode::SourceColor,
        })
    }

    fn apply(&mut self, edit: &ShaderEdit) -> Result<(), ShaderEditError> {
        match edit {
            ShaderEdit::AddNode {
                op,
                inputs,
                value,
                channel,
            } => {
                let wanted = op.inputs();
                if inputs.len() > wanted.len() {
                    return Err(ShaderEditError::WrongInputCount {
                        op: op.name(),
                        count: wanted.len(),
                        given: inputs.len(),
                    });
                }
                let mut read = Vec::with_capacity(wanted.len());
                for (slot, wants) in wanted.iter().enumerate() {
                    read.push(match inputs.get(slot) {
                        Some(source) => {
                            self.check_type(self.nodes.len(), slot, *source, *wants)?;
                            *source
                        }
                        None => self.default_for(*wants)?,
                    });
                }
                let value = value.unwrap_or(0.0);
                let channel = channel.unwrap_or(0);
                if !value.is_finite() {
                    return Err(ShaderEditError::NotFinite);
                }
                if channel > 3 {
                    return Err(ShaderEditError::BadChannel(channel));
                }
                let node = match op {
                    NodeKind::Constant => ShaderNode::Constant(value),
                    NodeKind::UvX => ShaderNode::UvX,
                    NodeKind::UvY => ShaderNode::UvY,
                    NodeKind::Time => ShaderNode::Time,
                    NodeKind::SourceColor => ShaderNode::SourceColor,
                    NodeKind::Channel => ShaderNode::Channel(read[0], channel),
                    NodeKind::Add => ShaderNode::Add(read[0], read[1]),
                    NodeKind::Multiply => ShaderNode::Multiply(read[0], read[1]),
                    NodeKind::Sin => ShaderNode::Sin(read[0]),
                    NodeKind::Fract => ShaderNode::Fract(read[0]),
                    NodeKind::Noise2D => ShaderNode::Noise2D(read[0], read[1]),
                    NodeKind::Color => ShaderNode::Color([read[0], read[1], read[2], read[3]]),
                };
                let at = self.push(node)?;
                self.added.push(at);
            }
            ShaderEdit::SetValue { node, value } => {
                if !value.is_finite() {
                    return Err(ShaderEditError::NotFinite);
                }
                self.node(*node)?;
                match self.nodes[*node].as_mut() {
                    Some(ShaderNode::Constant(v)) => *v = *value,
                    _ => return Err(ShaderEditError::NotAConstant(*node)),
                }
            }
            ShaderEdit::SetChannel { node, channel } => {
                if *channel > 3 {
                    return Err(ShaderEditError::BadChannel(*channel));
                }
                self.node(*node)?;
                match self.nodes[*node].as_mut() {
                    Some(ShaderNode::Channel(_, c)) => *c = *channel,
                    _ => return Err(ShaderEditError::NotAChannel(*node)),
                }
            }
            ShaderEdit::Connect { node, slot, source } => {
                let target = self.node(*node)?.clone();
                let kind = kind_of(&target);
                let wants = *kind
                    .inputs()
                    .get(*slot)
                    .ok_or(ShaderEditError::NoSuchInput {
                        op: kind.name(),
                        count: kind.inputs().len(),
                        slot: *slot,
                    })?;
                self.check_type(*node, *slot, *source, wants)?;
                if self.reads(*source, *node) {
                    return Err(ShaderEditError::Loop {
                        node: *node,
                        given: *source,
                    });
                }
                self.nodes[*node] = node::with_input(&target, *slot, *source);
            }
            ShaderEdit::RemoveNode { node } => {
                self.node(*node)?;
                if *node == self.output {
                    return Err(ShaderEditError::RemoveOutput);
                }
                // What read it reads a fresh node of the same kind of value instead.
                let kind = self.gives(*node)?;
                let readers: Vec<usize> = (0..self.nodes.len())
                    .filter(|i| {
                        self.nodes[*i]
                            .as_ref()
                            .is_some_and(|n| inputs_of(n).contains(node))
                    })
                    .collect();
                if !readers.is_empty() {
                    let fresh = self.default_for(kind)?;
                    for reader in readers {
                        if let Some(n) = self.nodes[reader].as_ref() {
                            self.nodes[reader] =
                                Some(node::map_inputs(n, |i| if i == *node { fresh } else { i }));
                        }
                    }
                }
                self.nodes[*node] = None;
            }
            ShaderEdit::SetOutput { node } => {
                if self.gives(*node)? != ValueKind::Color {
                    return Err(ShaderEditError::OutputNotColor(*node));
                }
                self.output = *node;
            }
            ShaderEdit::Prune => {
                let mut keep = vec![false; self.nodes.len()];
                let mut stack = vec![self.output];
                while let Some(at) = stack.pop() {
                    if std::mem::replace(&mut keep[at], true) {
                        continue;
                    }
                    if let Some(Some(n)) = self.nodes.get(at) {
                        stack.extend(inputs_of(n));
                    }
                }
                for (at, node) in self.nodes.iter_mut().enumerate() {
                    if !keep[at] {
                        *node = None;
                    }
                }
            }
        }
        Ok(())
    }

    fn check_type(
        &self,
        node: usize,
        slot: usize,
        source: usize,
        wants: ValueKind,
    ) -> Result<(), ShaderEditError> {
        let gives = self.gives(source)?;
        if gives == wants {
            return Ok(());
        }
        let name = |k: ValueKind| match k {
            ValueKind::Float => "number",
            ValueKind::Color => "color",
        };
        Err(ShaderEditError::WrongType {
            node,
            slot,
            given: source,
            wants: name(wants),
            gives: name(gives),
        })
    }

    /// The graph in an order where every node follows what it reads, keeping the order the nodes
    /// had wherever that holds; a loop is refused.
    fn finish(self) -> Result<Edited, ShaderEditError> {
        let live: Vec<usize> = (0..self.nodes.len())
            .filter(|i| self.nodes[*i].is_some())
            .collect();
        let mut waiting: Vec<usize> = vec![0; self.nodes.len()];
        let mut readers: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for &at in &live {
            if let Some(node) = &self.nodes[at] {
                for source in inputs_of(node) {
                    waiting[at] += 1;
                    readers[source].push(at);
                }
            }
        }
        // Lowest old number first among the nodes that are ready.
        let mut ready: std::collections::BTreeSet<usize> =
            live.iter().copied().filter(|i| waiting[*i] == 0).collect();
        let mut order = Vec::with_capacity(live.len());
        while let Some(at) = ready.pop_first() {
            order.push(at);
            for &reader in &readers[at] {
                waiting[reader] -= 1;
                if waiting[reader] == 0 {
                    ready.insert(reader);
                }
            }
        }
        if order.len() != live.len() {
            let stuck = live
                .iter()
                .copied()
                .find(|i| waiting[*i] > 0)
                .unwrap_or(self.output);
            return Err(ShaderEditError::Loop {
                node: stuck,
                given: stuck,
            });
        }
        let mut map: Vec<Option<usize>> = vec![None; self.nodes.len()];
        for (new, old) in order.iter().enumerate() {
            map[*old] = Some(new);
        }
        let nodes: Vec<ShaderNode> = order
            .iter()
            .filter_map(|old| {
                self.nodes[*old]
                    .as_ref()
                    .map(|n| node::map_inputs(n, |i| map[i].unwrap_or(0)))
            })
            .collect();
        let output = map[self.output].ok_or(ShaderEditError::NoSuchNode(self.output))?;
        let graph = ShaderGraph::new(nodes, output)?;
        let added = self.added.iter().filter_map(|old| map[*old]).collect();
        Ok(Edited { graph, map, added })
    }
}

/// `graph` with `edits` made, in order, all or none.
pub fn apply(graph: &ShaderGraph, edits: &[ShaderEdit]) -> Result<Edited, ShaderEditError> {
    let mut loose = Loose {
        nodes: graph.nodes().iter().cloned().map(Some).collect(),
        output: graph.output(),
        added: Vec::new(),
    };
    for edit in edits {
        loose.apply(edit)?;
    }
    loose.finish()
}

/// A graph to start from: the picture passed through unchanged.
pub fn starter() -> Result<ShaderGraph, ShaderGraphError> {
    let nodes = vec![
        ShaderNode::SourceColor,
        ShaderNode::Channel(0, 0),
        ShaderNode::Channel(0, 1),
        ShaderNode::Channel(0, 2),
        ShaderNode::Channel(0, 3),
        ShaderNode::Color([1, 2, 3, 4]),
    ];
    ShaderGraph::new(nodes, 5)
}
