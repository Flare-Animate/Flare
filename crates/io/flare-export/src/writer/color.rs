//! An instance's Color Effect as Animate writes it: a `color` element holding one `Color`, whose
//! attributes say the style (`brightness`, `tintMultiplier` and `tintColor`, `alphaMultiplier`,
//! or the eight multipliers and offsets of Advanced).

use flare_document::ColorEffect;

use super::xml::{Attr, Xml, a};
use super::{hex, num};

/// Writes the effect after the instance's matrix; nothing for none.
pub(super) fn write_color(out: &mut Xml, effect: ColorEffect) {
    let attrs: Vec<Attr> = match effect {
        ColorEffect::None => return,
        ColorEffect::Brightness(value) => vec![a("brightness", num(f64::from(value)))],
        ColorEffect::Tint { color, amount } => vec![
            a("tintMultiplier", num(f64::from(amount))),
            a("tintColor", hex(color)),
        ],
        ColorEffect::Alpha(value) => vec![a("alphaMultiplier", num(f64::from(value)))],
        ColorEffect::Advanced(transform) => {
            let [r, g, b, al] = transform.multiply.map(|m| num(f64::from(m)));
            let [ro, go, bo, ao] = transform.add.map(|o| num(f64::from(o).round()));
            vec![
                a("alphaMultiplier", al),
                a("redMultiplier", r),
                a("greenMultiplier", g),
                a("blueMultiplier", b),
                a("alphaOffset", ao),
                a("redOffset", ro),
                a("greenOffset", go),
                a("blueOffset", bo),
            ]
        }
    };
    out.open("color", []);
    out.empty("Color", attrs);
    out.close("color");
}
