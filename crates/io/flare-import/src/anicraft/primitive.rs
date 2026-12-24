//! AniCraft's Rectangle and Oval Primitives (its `primitive` field on a shape): the parameters the
//! outline was drawn with. Read as Flare's `Primitive`, held to its ranges; the outline itself is
//! the shape's path, and Flare keeps the primitive only while that path is the one the parameters
//! draw (`Shape::live_primitive`), so a primitive whose outline does not match is a plain shape.

use flare_document::Primitive;
use serde_json::Value;

/// The primitive a shape's `primitive` value describes, or why it is not read.
pub fn primitive_of(value: &Value) -> Result<Primitive, String> {
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "a primitive has no kind".to_owned())?;
    let number = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
    };
    let or = |key: &str| number(key).unwrap_or(0.0);
    let primitive = match kind {
        "rect" => {
            let radii = match value.get("radii").and_then(Value::as_array) {
                Some(list) => {
                    let mut out = [0.0; 4];
                    for (slot, v) in out.iter_mut().zip(list) {
                        *slot = v.as_f64().filter(|f| f.is_finite()).unwrap_or(0.0);
                    }
                    out
                }
                None => [0.0; 4],
            };
            Primitive::Rect {
                w: number("w").ok_or("a rectangle primitive has no width")?,
                h: number("h").ok_or("a rectangle primitive has no height")?,
                radii,
            }
        }
        "oval" => Primitive::Oval {
            w: number("w").ok_or("an oval primitive has no width")?,
            h: number("h").ok_or("an oval primitive has no height")?,
            start: or("start"),
            end: or("end"),
            // AniCraft writes the hole as a share of the radius, 0 to 0.99.
            inner: or("inner"),
            closed: value.get("closed").and_then(Value::as_bool).unwrap_or(true),
        },
        other => return Err(format!("a {other} primitive is not read")),
    };
    Ok(primitive.sanitized())
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_rectangle_and_an_oval_are_read_with_their_numbers() {
        assert_eq!(
            primitive_of(&json!({"kind": "rect", "w": 120, "h": 80, "radii": [10, 0, -15, 4]})),
            Ok(Primitive::Rect {
                w: 120.0,
                h: 80.0,
                radii: [10.0, 0.0, -15.0, 4.0]
            })
        );
        // The optional numbers default as AniCraft's do: no radii, a whole closed oval.
        assert_eq!(
            primitive_of(&json!({"kind": "oval", "w": 10, "h": 6})),
            Ok(Primitive::Oval {
                w: 10.0,
                h: 6.0,
                start: 0.0,
                end: 0.0,
                inner: 0.0,
                closed: true
            })
        );
        assert_eq!(
            primitive_of(&json!({"kind": "rect", "w": 10, "h": 6})),
            Ok(Primitive::Rect {
                w: 10.0,
                h: 6.0,
                radii: [0.0; 4]
            })
        );
    }

    #[test]
    fn a_missing_size_or_an_unknown_kind_is_refused() {
        assert!(primitive_of(&json!({"kind": "rect", "h": 6})).is_err());
        assert!(primitive_of(&json!({"kind": "star", "w": 1, "h": 1})).is_err());
        assert!(primitive_of(&json!({"w": 1, "h": 1})).is_err());
    }

    #[test]
    fn numbers_are_held_to_their_ranges() {
        let p = primitive_of(&json!({"kind": "oval", "w": 10, "h": 10, "inner": 7, "start": -90}))
            .expect("reads");
        assert_eq!(
            p,
            Primitive::Oval {
                w: 10.0,
                h: 10.0,
                start: 270.0,
                end: 0.0,
                inner: flare_document::MAX_PRIMITIVE_INNER,
                closed: true
            }
        );
    }
}
