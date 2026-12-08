//! The mapping from the editor's state to what the status shows.

use flare_animate::Tool;
use flare_platform::presence::PresenceState;

use super::presence::state_of;

#[test]
fn a_drawing_tool_shows_drawing_and_the_other_tools_show_editing() {
    assert_eq!(state_of(false, Tool::Pencil), PresenceState::Drawing);
    assert_eq!(state_of(false, Tool::Rectangle), PresenceState::Drawing);
    assert_eq!(
        state_of(false, Tool::Select),
        PresenceState::EditingTimeline
    );
    assert_eq!(
        state_of(false, Tool::Eraser),
        PresenceState::EditingTimeline
    );
}

#[test]
fn playback_shows_idle_whatever_the_tool() {
    assert_eq!(state_of(true, Tool::Pencil), PresenceState::Idle);
    assert_eq!(state_of(true, Tool::Select), PresenceState::Idle);
}
