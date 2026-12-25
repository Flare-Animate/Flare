//! The frame of a symbol an instance shows: how its own clock runs (`Playback`) from the frame its
//! span began. Used by the evaluator and the level, so a publisher counts a symbol the same way.

use flare_document::{Playback, SymbolKind};

/// The frame of its symbol an instance shows `elapsed` frames after its span began. A Button
/// holds its first frame. A Graphic follows its playback: it starts at its first frame and then
/// loops, plays to the end and holds the last frame, or holds the first frame; the reverse modes
/// count down instead, wrapping or holding the symbol's first frame. A Movie Clip
/// loops from its first frame, as it would in a movie.
pub(crate) fn child_frame(kind: SymbolKind, playback: Playback, elapsed: u64, length: u64) -> u32 {
    use flare_document::PlayMode;
    // A symbol with no frames has nothing to show; frame 0 keeps the modulo below defined.
    if length == 0 {
        return 0;
    }
    let last = length - 1;
    let frame = match kind {
        SymbolKind::Button => 0,
        SymbolKind::MovieClip => elapsed % length,
        SymbolKind::Graphic => {
            let first = u64::from(playback.first_frame).min(last);
            match playback.mode {
                PlayMode::SingleFrame => first,
                PlayMode::PlayOnce => (first + elapsed).min(last),
                PlayMode::Loop => (first + elapsed) % length,
                PlayMode::PlayOnceReverse => first.saturating_sub(elapsed),
                // `first < length`, so adding `length` keeps the subtraction from going below 0.
                PlayMode::LoopReverse => (first + length - elapsed % length) % length,
            }
        }
    };
    u32::try_from(frame).unwrap_or(u32::MAX)
}
