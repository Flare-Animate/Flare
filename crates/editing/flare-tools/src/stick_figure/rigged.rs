//! The poseable stick figure: each limb is a symbol of its own, drawn about the joint it turns on;
//! one more symbol holds an instance of each limb at its joint; and a rig for that symbol has a
//! bone for each limb, with the angle limits a body has at the neck, back, shoulders, elbows,
//! hips and knees. The scene gets one layer holding an instance of the figure's symbol. All of it
//! is one command batch, so one undo step.

use std::num::NonZeroU32;

use flare_commands::Command;
use flare_core::{InstanceId, LayerId, Rgba8, SceneId, ShapeId, SymbolId, Transform2D};
use flare_document::{
    Content, Document, FrameSpan, Instance, Layer, RigAsset, Shape, Symbol, SymbolKind, Timeline,
};
use flare_rig::{AngleLimit, Bone, Rig, RigCommand};
use glamx::DAffine2;

use super::{StickFigure, StickRefusal, polyline, stroke_of};
use crate::common::scene_timeline;

/// Limbs, and so bones and limb symbols: head, body, then upper and lower arm and leg of each
/// side, left first.
pub const RIG_PARTS: usize = 10;

/// The names of what a rigged figure makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RigNames {
    /// The figure's symbol, and the scene layer that holds it.
    pub figure: String,
    /// One for each of [`RIG_PARTS`], in order: they name the limb symbols, the layers inside the
    /// figure and the bones.
    pub limbs: Vec<String>,
}

impl RigNames {
    /// The names from the six part names (as [`super::PART_NAMES`]) and the words that tell the
    /// upper from the lower half of a limb.
    pub fn new(figure: &str, parts: &[&str], upper: &str, lower: &str) -> Option<Self> {
        let [head, body, arm_l, arm_r, leg_l, leg_r] = parts else {
            return None;
        };
        let halves = |name: &str| [format!("{name} {upper}"), format!("{name} {lower}")];
        let mut limbs = vec![(*head).to_string(), (*body).to_string()];
        for limb in [arm_l, arm_r, leg_l, leg_r] {
            limbs.extend(halves(limb));
        }
        Some(Self {
            figure: figure.to_string(),
            limbs,
        })
    }

    /// The names when nothing translates them.
    pub fn english() -> Self {
        Self::new("Stick figure", &super::PART_NAMES, "upper", "lower").unwrap_or(Self {
            figure: String::new(),
            limbs: Vec::new(),
        })
    }
}

/// What a rigged figure made.
#[derive(Debug, Clone, PartialEq)]
pub struct RiggedPlaced {
    pub commands: Vec<Command>,
    /// The symbol that holds the limbs, and carries the rig.
    pub symbol: SymbolId,
    /// The scene layer holding the figure.
    pub layer: LayerId,
    /// The limb symbols, in bone order.
    pub limbs: Vec<SymbolId>,
    /// The rig's bone names, in order.
    pub bones: Vec<String>,
}

/// One limb in the figure's rest pose, in units of the figure's height from the shoulders.
struct Limb {
    from: (f64, f64),
    to: (f64, f64),
    /// The bone this one hangs from.
    parent: Option<usize>,
    /// Allowed turn from the rest pose, in radians.
    limit: (f64, f64),
    /// The head is a circle; the rest are lines.
    head: bool,
}

fn limbs(h: f64) -> Vec<Limb> {
    let r = 0.12 * h;
    let neck = 0.03 * h;
    let hip = 0.31 * h;
    let line = |from, to, parent, limit| Limb {
        from,
        to,
        parent,
        limit,
        head: false,
    };
    let mut out = vec![
        Limb {
            from: (0.0, 0.0),
            to: (0.0, -(neck + 2.0 * r)),
            parent: None,
            limit: (-0.7, 0.7),
            head: true,
        },
        line((0.0, 0.0), (0.0, hip), None, (-0.6, 0.6)),
    ];
    for side in [-1.0, 1.0] {
        let elbow = (side * 0.13 * h, 0.12 * h);
        let hand = (side * 0.2 * h, 0.26 * h);
        let parent = out.len();
        out.push(line((0.0, 0.0), elbow, None, (-3.0, 3.0)));
        // An elbow folds one way: the hand toward the shoulder.
        let fold = if side < 0.0 { (0.0, 2.6) } else { (-2.6, 0.0) };
        out.push(line(elbow, hand, Some(parent), fold));
    }
    for side in [-1.0, 1.0] {
        let knee = (side * 0.08 * h, hip + 0.2 * h);
        let foot = (side * 0.14 * h, hip + 0.42 * h);
        let parent = out.len();
        out.push(line((0.0, hip), knee, Some(1), (-1.2, 1.2)));
        let bend = if side < 0.0 { (0.0, 2.4) } else { (-2.4, 0.0) };
        out.push(line(knee, foot, Some(parent), bend));
    }
    out
}

fn one_frame(content: Content) -> FrameSpan {
    FrameSpan::new(0, NonZeroU32::MIN, content)
}

fn graphic(name: &str, content: Content) -> Result<Symbol, StickRefusal> {
    let layer = Layer::new(LayerId::new(), name, vec![one_frame(content)])
        .map_err(|_| StickRefusal::NoRig)?;
    Ok(
        Symbol::new(SymbolId::new(), name, Timeline::new(vec![layer]))
            .with_kind(SymbolKind::Graphic),
    )
}

fn translation(x: f64, y: f64) -> Result<Transform2D, StickRefusal> {
    Transform2D::new(DAffine2::from_translation(glamx::DVec2::new(x, y)))
        .map_err(|_| StickRefusal::BadFigure)
}

/// Places a poseable figure at `frame` of `scene`: limb symbols, the figure symbol with its rig,
/// and one scene layer with an instance of it, from `frame` to the end of the scene (one frame in
/// an empty one). The figure's `x` and `top` and `height` are as for [`super::place`].
pub fn place_rigged(
    document: &Document,
    scene: SceneId,
    frame: u32,
    figure: &StickFigure,
    names: &RigNames,
) -> Result<RiggedPlaced, StickRefusal> {
    if names.limbs.len() != RIG_PARTS
        || names.limbs.iter().any(|n| n.trim().is_empty())
        || names.figure.trim().is_empty()
    {
        return Err(StickRefusal::BadNames);
    }
    let timeline = scene_timeline(document, scene).ok_or(StickRefusal::NoSuchScene)?;
    let stroke = stroke_of(figure)?;
    let h = figure.height;
    let shoulder_y = figure.top + 0.27 * h;
    let defs = limbs(h);
    let mut commands = Vec::with_capacity(RIG_PARTS + 4);
    let mut limb_symbols = Vec::with_capacity(RIG_PARTS);
    let mut inside = Vec::with_capacity(RIG_PARTS);
    let mut rig = Vec::with_capacity(RIG_PARTS);
    let mut absolute: Vec<f64> = Vec::with_capacity(RIG_PARTS);
    for (def, name) in defs.iter().zip(&names.limbs) {
        let (dx, dy) = (def.to.0 - def.from.0, def.to.1 - def.from.1);
        let shape = if def.head {
            let r = 0.12 * h;
            Shape::ellipse(
                ShapeId::new(),
                0.0,
                -(0.03 * h + r),
                r,
                r,
                Rgba8::TRANSPARENT,
            )
            .ok_or(StickRefusal::BadFigure)?
        } else {
            // The body also reaches up to the neck, above the shoulders its bone starts at.
            let top = if def.parent.is_none() && def.to.0 == 0.0 {
                -0.03 * h
            } else {
                0.0
            };
            Shape::new(
                ShapeId::new(),
                polyline(&[(0.0, top), (dx, dy)])?,
                Rgba8::TRANSPARENT,
            )
            .map_err(|_| StickRefusal::BadFigure)?
        }
        .with_stroke(stroke)
        .merged(figure.merged);
        let symbol = graphic(name, Content::Shape(shape))?;
        let instance = Instance::new(
            InstanceId::new(),
            symbol.id(),
            translation(def.from.0, def.from.1)?,
        );
        let layer = Layer::new(
            LayerId::new(),
            name.as_str(),
            vec![one_frame(Content::Instance(instance.clone()))],
        )
        .map_err(|_| StickRefusal::TooMany)?;
        let parent_angle = def.parent.map_or(0.0, |p| absolute[p]);
        let angle = dy.atan2(dx);
        absolute.push(angle);
        rig.push(RigCommand::AddBone(Bone {
            name: name.clone(),
            parent: def.parent,
            length: dx.hypot(dy),
            rest_angle: angle - parent_angle,
            limit: Some(
                AngleLimit::new(def.limit.0, def.limit.1).map_err(|_| StickRefusal::NoRig)?,
            ),
            target: Some(instance.id()),
        }));
        limb_symbols.push(symbol.id());
        inside.push(layer);
        commands.push(Command::AddSymbol(symbol));
    }
    let holder = Symbol::new(
        SymbolId::new(),
        names.figure.as_str(),
        Timeline::new(inside),
    )
    .with_kind(SymbolKind::Graphic);
    let symbol = holder.id();
    let rig = Rig::new(symbol, SymbolKind::Graphic)
        .apply(&rig)
        .map_err(|_| StickRefusal::NoRig)?;
    let text = serde_json::to_string(&rig).map_err(|_| StickRefusal::NoRig)?;
    let asset = RigAsset::new(symbol, text).map_err(|_| StickRefusal::NoRig)?;
    let mut assets = document.rig_assets().to_vec();
    assets.push(asset);
    commands.push(Command::AddSymbol(holder));
    commands.push(Command::SetRigAssets(assets));
    let to_end = u32::try_from(timeline.frame_count())
        .unwrap_or(u32::MAX)
        .saturating_sub(frame);
    let duration = NonZeroU32::new(to_end).unwrap_or(NonZeroU32::MIN);
    let layer = LayerId::new();
    let placed = Instance::new(
        InstanceId::new(),
        symbol,
        translation(figure.x, shoulder_y)?,
    );
    let scene_layer = Layer::new(
        layer,
        names.figure.as_str(),
        vec![FrameSpan::new(frame, duration, Content::Instance(placed))],
    )
    .map_err(|_| StickRefusal::TooMany)?;
    commands.push(Command::AddLayer {
        scene,
        layer: scene_layer,
    });
    commands.push(Command::MoveLayer {
        scene,
        layer,
        index: 0,
    });
    Ok(RiggedPlaced {
        commands,
        symbol,
        layer,
        limbs: limb_symbols,
        bones: rig.bones.iter().map(|b| b.name.clone()).collect(),
    })
}
