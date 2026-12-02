//! An instance's Color Effect as Animate writes it, and what is done with odd values.
#![allow(clippy::expect_used)]

use std::collections::HashMap;

use flare_core::Rgba8;
use flare_document::{ColorEffect, ColorTransform, Content};
use flare_import::{FileSource, Severity, import_xfl};

#[derive(Default)]
struct Files(HashMap<String, String>);

impl FileSource for Files {
    fn read(&self, name: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.0.get(name).map(|s| s.clone().into_bytes()))
    }
}

/// The effect of an instance whose `color` element holds `<Color {attrs}/>`, and the notes.
fn import(attrs: &str) -> (ColorEffect, Vec<(Severity, String)>) {
    let main = format!(
        r#"<DOMDocument><symbols><Include href="Ball.xml"/></symbols><timelines><DOMTimeline name="S"><layers><DOMLayer name="L"><frames><DOMFrame index="0" duration="1"><elements><DOMSymbolInstance libraryItemName="Ball"><color><Color {attrs}/></color></DOMSymbolInstance></elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timelines></DOMDocument>"#
    );
    let mut files = Files::default();
    files.0.insert("DOMDocument.xml".into(), main);
    files.0.insert(
        "LIBRARY/Ball.xml".into(),
        r#"<DOMSymbolItem name="Ball" symbolType="graphic"/>"#.into(),
    );
    let imported = import_xfl(&files).expect("import");
    let span = &imported.document.scenes()[0].timeline().layers()[0].spans()[0];
    let Content::Instance(instance) = span.content() else {
        panic!("an instance");
    };
    let notes = imported
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("color"))
        .map(|d| (d.severity, d.message.clone()))
        .collect();
    (instance.color_effect(), notes)
}

#[test]
fn each_style_is_told_apart_by_its_attributes() {
    assert_eq!(
        import(r#"brightness="0.4""#).0,
        ColorEffect::Brightness(0.4)
    );
    assert_eq!(
        import(r##"tintMultiplier="0.3" tintColor="#00FF80""##).0,
        ColorEffect::Tint {
            color: Rgba8::opaque(0, 255, 128),
            amount: 0.3
        }
    );
    assert_eq!(
        import(r#"alphaMultiplier="0.2""#).0,
        ColorEffect::Alpha(0.2)
    );
    assert_eq!(
        import(r#"alphaMultiplier="0.5" redOffset="40""#).0,
        ColorEffect::Advanced(ColorTransform {
            multiply: [1.0, 1.0, 1.0, 0.5],
            add: [40.0, 0.0, 0.0, 0.0],
        })
    );
    let (effect, notes) = import(r#"brightness="0.4""#);
    assert_eq!(effect, ColorEffect::Brightness(0.4));
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_value_beyond_animates_range_is_brought_into_it_with_a_note() {
    let (effect, notes) = import(r#"brightness="3""#);
    assert_eq!(effect, ColorEffect::Brightness(1.0));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].0, Severity::Info);
}

#[test]
fn a_value_that_is_not_a_number_leaves_the_effect_out_with_a_warning() {
    for attrs in [
        r#"alphaMultiplier="half""#,
        r#"brightness="NaN""#,
        r##"tintMultiplier="0.5" tintColor="orange""##,
    ] {
        let (effect, notes) = import(attrs);
        assert_eq!(effect, ColorEffect::None, "{attrs}");
        assert_eq!(notes.len(), 1, "{attrs}: {notes:?}");
        assert_eq!(notes[0].0, Severity::Warning);
    }
}
