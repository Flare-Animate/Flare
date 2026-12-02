//! The clips of the timeline: a keyframe that shows a video or a picture of the Library is
//! drawn as a video editor draws a clip, a colored bar with the asset's name on it, so it can be
//! found among drawn keyframes and moved, trimmed or cut like one.

use flare_document::{Content, Document, FrameSpan};

/// What kind of clip a keyframe is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    Video,
    Image,
}

/// The color of a clip's bar: a soft violet for a video, the picture's warm grey a shade
/// deeper for a picture, light enough for the black keyframe marks on it.
pub fn clip_color(kind: ClipKind) -> [u8; 3] {
    match kind {
        ClipKind::Video => [176, 160, 222],
        ClipKind::Image => [210, 186, 170],
    }
}

/// The name a keyframe is shown with when it is a clip: one element that is a video's
/// instance or a picture. None for anything else.
pub fn clip_of(document: &Document, span: &FrameSpan) -> Option<(ClipKind, String)> {
    if span.element_count() != 1 {
        return None;
    }
    match span.content() {
        Content::Instance(instance) => {
            let symbol = document.symbol(instance.symbol())?;
            symbol.video()?;
            Some((ClipKind::Video, symbol.name().to_owned()))
        }
        Content::Bitmap(picture) => {
            let bitmap = document.bitmap(picture.bitmap())?;
            Some((ClipKind::Image, bitmap.name().to_owned()))
        }
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use crate::media::tests::{drawn, fixture};
    use crate::media::{AssetId, Track, place};

    #[test]
    fn a_video_or_picture_keyframe_is_a_clip_named_after_its_asset() {
        let mut f = fixture();
        for (asset, frame) in [(AssetId::Video(f.video), 0), (AssetId::Image(f.image), 0)] {
            let placed = place(f.session.document(), f.scene, asset, Track::NewLayer, frame)
                .expect("placed");
            f.session.apply(placed.commands).expect("applies");
        }
        let document = f.session.document();
        let layers = document.scenes()[0].timeline().layers();
        let clip = |i: usize| clip_of(document, &layers[i].spans()[0]);
        assert_eq!(clip(0), None, "a drawing");
        assert_eq!(clip(1), Some((ClipKind::Video, "walk".to_owned())));
        assert_eq!(clip(2), Some((ClipKind::Image, "p99".to_owned())));
        assert_eq!(clip_of(document, &drawn(0, 1)), None);
        assert_ne!(clip_color(ClipKind::Video), clip_color(ClipKind::Image));
    }
}
