//! What a layer's folders say about it: whether one hides it, and how see-through they make it.

/// Whether a folder above `layers[index]` that holds it (directly or through other folders) is
/// hidden. Parents are always earlier layers, so one pass up the list finds them all.
pub(crate) fn hidden_by_folder(layers: &[flare_document::Layer], index: usize) -> bool {
    let mut parent = layers[index].parent();
    while let Some(id) = parent {
        let Some(folder) = layers[..index].iter().find(|l| l.id() == id) else {
            return false;
        };
        if !folder.is_visible() {
            return true;
        }
        parent = folder.parent();
    }
    false
}

/// Whether `layers[index]` is muted, by itself or by a folder that holds it.
pub(crate) fn muted(layers: &[flare_document::Layer], index: usize) -> bool {
    climb(layers, index).any(|l| l.is_muted())
}

/// Whether solo hides `layers[index]`: some layer of the list is solo, and neither it nor a
/// folder holding it is. A folder holding a solo layer is not hidden, so what it groups is not
/// hidden with it.
pub(crate) fn hidden_by_solo(layers: &[flare_document::Layer], index: usize) -> bool {
    layers.iter().any(flare_document::Layer::is_solo)
        && !climb(layers, index).any(|l| l.is_solo())
        && !layers
            .iter()
            .enumerate()
            .any(|(i, l)| l.is_solo() && i != index && within(layers, i, layers[index].id()))
}

/// `layers[index]` and then each folder that holds it, inner to outer. Parents are earlier
/// layers, so the climb is bounded by the list.
fn climb(
    layers: &[flare_document::Layer],
    index: usize,
) -> impl Iterator<Item = &flare_document::Layer> {
    let mut next = layers.get(index);
    let mut steps = 0;
    std::iter::from_fn(move || {
        let here = next?;
        steps += 1;
        next = if steps > index {
            None
        } else {
            here.parent()
                .and_then(|id| layers[..index].iter().find(|l| l.id() == id))
        };
        Some(here)
    })
}

/// How opaque the stage draws `layers[index]` while it is edited: its own view opacity times that
/// of every folder it is in, from 0 to 1. Bounded by the number of layers, so a damaged list of
/// parents cannot loop.
pub(crate) fn view_alpha_of(layers: &[flare_document::Layer], index: usize) -> f32 {
    let percent = |l: &flare_document::Layer| f32::from(l.view_opacity()) / 100.0;
    let mut alpha = percent(&layers[index]);
    let mut parent = layers[index].parent();
    for _ in 0..index {
        let Some(folder) = parent.and_then(|id| layers[..index].iter().find(|l| l.id() == id))
        else {
            break;
        };
        alpha *= percent(folder);
        parent = folder.parent();
    }
    alpha
}

/// Whether `layers[index]` is `layer` or lies inside it, directly or through other folders.
/// Parents are earlier layers, so the climb is bounded by the list.
pub(crate) fn within(
    layers: &[flare_document::Layer],
    index: usize,
    layer: flare_core::LayerId,
) -> bool {
    if layers[index].id() == layer {
        return true;
    }
    let mut parent = layers[index].parent();
    for _ in 0..index {
        let Some(id) = parent else {
            return false;
        };
        if id == layer {
            return true;
        }
        parent = layers[..index]
            .iter()
            .find(|l| l.id() == id)
            .and_then(flare_document::Layer::parent);
    }
    false
}
