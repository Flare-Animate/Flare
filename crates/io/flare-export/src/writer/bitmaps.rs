//! Library bitmaps in XFL, and the places that use them: a `DOMBitmapItem` in the document's
//! `media`, whose lossless PNG sits in `LIBRARY/`; a `DOMBitmapInstance` that names the item and
//! places it; and a `BitmapFill` that names the item by its name and places it by a matrix.
//!
//! The fill's matrix is in SWF units, as XFL writes it: a bitmap pixel is 20 twips, so the matrix's
//! linear part is the fill's transform times 20, and its translation is as it is. `flare-import`
//! reads it back the same way (`xfl/bitmap_fill.rs`), so a round trip keeps the placement.
//!
//! What is not written: a bitmap instance's Asset Warp (its pins are not kept, as for shapes), a
//! fill's smoothing flag (every item is written smooth, which is what the importer reads), and a
//! bitmap's photo compression (every bitmap is written lossless).

use std::collections::HashSet;

use flare_core::BitmapId;
use flare_document::{BitmapFill, BitmapInstance, Document};

use super::shapes::precise;
use super::*;

/// One library bitmap as XFL names it: the item's name, and the PNG file under `LIBRARY/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BitmapItem {
    pub id: BitmapId,
    pub name: String,
    pub file: String,
}

/// The bitmap items of the document, named uniquely (XFL names a bitmap by its item name, which
/// must not repeat) and given a file each.
pub(super) fn plan(
    document: &Document,
    notes: &mut Vec<Diagnostic>,
    taken: &HashSet<String>,
) -> Vec<BitmapItem> {
    let mut names: HashSet<String> = HashSet::new();
    // A file the original holds is never written over: it stays as it was, and a new one is named
    // beside it.
    let mut files: HashSet<String> = taken.iter().map(|f| f.to_lowercase()).collect();
    let mut items = Vec::new();
    for bitmap in document.bitmaps() {
        let base = match bitmap.name().trim() {
            "" => "Bitmap".to_owned(),
            name => name.to_owned(),
        };
        let mut name = base.clone();
        let mut k = 2;
        while !names.insert(name.clone()) {
            name = format!("{base} {k}");
            k += 1;
        }
        if name != base {
            notes.push(Diagnostic {
                severity: Severity::Warning,
                location: format!("bitmap \"{base}\""),
                message: format!(
                    "the library needs unique names, so one copy was renamed \"{name}\""
                ),
            });
        }
        let stem = safe_stem(&name);
        let mut file = format!("{stem}.png");
        let mut k = 2;
        while !files.insert(file.to_lowercase()) {
            file = format!("{stem} {k}.png");
            k += 1;
        }
        items.push(BitmapItem {
            id: bitmap.id(),
            name,
            file,
        });
    }
    items
}

/// The item a bitmap is written as, by its id.
pub(super) fn item_of(items: &[BitmapItem], id: BitmapId) -> Option<&BitmapItem> {
    items.iter().find(|item| item.id == id)
}

/// Each bitmap's PNG, under its `LIBRARY/` name. Lossless, straight alpha, as the pixels are.
pub(super) fn png_files(
    document: &Document,
    items: &[BitmapItem],
) -> Result<Vec<(String, Vec<u8>)>, ExportError> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(bitmap) = document.bitmap(item.id) else {
            continue;
        };
        out.push((format!("LIBRARY/{}", item.file), encode_png(bitmap)?));
    }
    Ok(out)
}

fn encode_png(bitmap: &flare_document::Bitmap) -> Result<Vec<u8>, ExportError> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, bitmap.width(), bitmap.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| ExportError::Io(std::io::Error::other(e.to_string())))?;
        writer
            .write_image_data(bitmap.pixels())
            .map_err(|e| ExportError::Io(std::io::Error::other(e.to_string())))?;
    }
    Ok(bytes)
}

/// The `media` list of the main document: one `DOMBitmapItem` per bitmap.
pub(super) fn write_media(out: &mut Xml, items: &[BitmapItem]) {
    if items.is_empty() {
        return;
    }
    out.open("media", []);
    for item in items {
        // Smoothing is on, as the importer reads it (a fill's own smoothing is not written).
        out.empty(
            "DOMBitmapItem",
            [
                a("name", &item.name),
                a("href", &item.file),
                a("allowSmoothing", "true"),
            ],
        );
    }
    out.close("media");
}

/// A bitmap instance as XFL has it: a `DOMBitmapInstance` naming its item, with its matrix and,
/// when it is see-through, its alpha. The warp is reported and not written.
pub(super) fn write_instance(
    out: &mut Xml,
    instance: &BitmapInstance,
    items: &[BitmapItem],
    place: &str,
    notes: &mut Vec<Diagnostic>,
) {
    let Some(item) = item_of(items, instance.bitmap()) else {
        notes.push(Diagnostic {
            severity: Severity::Warning,
            location: place.to_owned(),
            message: "a bitmap instance of a bitmap the library does not hold was not written"
                .into(),
        });
        return;
    };
    if instance.warp().is_some() {
        notes.push(Diagnostic {
            severity: Severity::Info,
            location: place.to_owned(),
            message:
                "an Asset Warp on a bitmap was written as its placement; its pins are not kept"
                    .into(),
        });
    }
    out.open("DOMBitmapInstance", [a("libraryItemName", &item.name)]);
    write_matrix(out, instance.transform().as_affine().to_cols_array(), 1.0);
    let alpha = instance.opacity();
    if alpha < 1.0 {
        out.open("color", []);
        out.empty("Color", [a("alphaMultiplier", precise(f64::from(alpha)))]);
        out.close("color");
    }
    out.close("DOMBitmapInstance");
}

/// A matrix element holding `cols` (a, b, c, d, tx, ty) with its linear part scaled by `scale`.
fn write_matrix(out: &mut Xml, cols: [f64; 6], scale: f64) {
    out.open("matrix", []);
    out.empty(
        "Matrix",
        [
            a("a", precise(cols[0] * scale)),
            a("b", precise(cols[1] * scale)),
            a("c", precise(cols[2] * scale)),
            a("d", precise(cols[3] * scale)),
            a("tx", precise(cols[4])),
            a("ty", precise(cols[5])),
        ],
    );
    out.close("matrix");
}

/// A bitmap fill as XFL has it, inside its `FillStyle`: a `BitmapFill` naming the item. Returns
/// `false` when the library does not hold the bitmap, so the caller writes the flat colour.
pub(super) fn write_fill(out: &mut Xml, fill: &BitmapFill, items: &[BitmapItem]) -> bool {
    let Some(item) = item_of(items, fill.bitmap()) else {
        return false;
    };
    let mut attrs = vec![a("bitmapPath", &item.name)];
    if !fill.tiled() {
        attrs.push(a("bitmapIsClipped", "true"));
    }
    out.open("BitmapFill", attrs);
    write_matrix(out, fill.transform().as_affine().to_cols_array(), 20.0);
    out.close("BitmapFill");
    true
}
