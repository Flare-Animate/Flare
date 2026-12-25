//! Discord Rich Presence in the workspace: the preference, how it is kept, and whether a
//! presence is wanted on this surface.

use super::*;
use crate::workspace::PresenceSupport;

#[test]
fn the_status_is_on_by_default_and_a_file_from_before_it_reads_as_on() {
    let mut ws = workspace();
    assert!(ws.preferences().discord_presence);
    assert!(ws.discord_presence());
    ws.restore_preferences("{}").expect("an old file");
    assert!(ws.discord_presence());
}

#[test]
fn the_choice_is_kept_with_the_preferences() {
    let mut ws = workspace();
    let mut prefs = ws.preferences();
    prefs.discord_presence = false;
    ws.apply_preferences(&prefs);
    assert!(!ws.discord_presence());
    let json = ws.preferences_json().expect("serializes");
    let mut again = workspace();
    again.restore_preferences(&json).expect("restores");
    assert!(!again.discord_presence());
}

#[test]
fn a_presence_is_wanted_only_where_discord_can_be_reached_and_the_person_wants_it() {
    let mut ws = workspace();
    assert_eq!(
        ws.presence_support(),
        PresenceSupport::Browser,
        "the default surface"
    );
    assert!(!ws.presence_wanted());

    ws.set_presence_support(PresenceSupport::Available);
    assert!(ws.presence_wanted());

    let mut prefs = ws.preferences();
    prefs.discord_presence = false;
    ws.apply_preferences(&prefs);
    assert!(
        !ws.presence_wanted(),
        "turning it off in Preferences stops it"
    );

    ws.set_presence_support(PresenceSupport::NotBuilt);
    let mut prefs = ws.preferences();
    prefs.discord_presence = true;
    ws.apply_preferences(&prefs);
    assert!(
        !ws.presence_wanted(),
        "a build without an application id cannot present"
    );
}

#[test]
fn drawing_tools_are_the_ones_that_make_shapes() {
    assert!(Tool::Pencil.draws());
    assert!(Tool::Rectangle.draws());
    assert!(Tool::Brush.draws());
    assert!(!Tool::Select.draws());
    assert!(!Tool::Eraser.draws());
    assert!(!Tool::Hand.draws());
}
