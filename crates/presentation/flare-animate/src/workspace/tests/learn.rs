//! The Learn page: its lessons open what they teach, and the first-run welcome is kept once it
//! has been read.

use super::*;
use crate::workspace::learn::{LESSONS, Lesson};

fn lesson(id: &str) -> &'static Lesson {
    LESSONS
        .iter()
        .find(|lesson| lesson.id == id)
        .expect("a lesson with that id")
}

#[test]
fn help_learn_opens_home_on_the_lessons() {
    let mut ws = workspace();
    assert!(!ws.home_shown());
    ws.perform(MenuAction::Learn);
    assert!(ws.home_shown());
    assert_eq!(ws.home.tab, crate::workspace::learn::HomeTab::Learn);
}

#[test]
fn trying_a_lesson_leaves_home_and_starts_its_tour() {
    let mut ws = workspace();
    ws.set_home(true);
    ws.home.tab = crate::workspace::learn::HomeTab::Learn;
    ws.try_lesson(lesson("publish"));
    assert!(!ws.home_shown(), "the workspace takes over");
    assert!(ws.tour_active(), "the lesson walks the real widgets");
    assert!(ws.home.welcome_seen, "following a lesson is being welcomed");
}

#[test]
fn every_lesson_can_be_followed_from_home() {
    for lesson in &LESSONS {
        let mut ws = workspace();
        ws.set_home(true);
        ws.try_lesson(lesson);
        assert!(!ws.home_shown(), "{} leaves Home", lesson.id);
        assert!(ws.tour_active(), "{} starts a tour", lesson.id);
    }
}

#[test]
fn the_welcome_is_read_once_and_its_dismissal_survives_a_restart() {
    let mut ws = workspace();
    assert!(!ws.home.welcome_seen, "a new installation shows it");
    ws.dismiss_welcome();
    assert!(ws.home.welcome_seen);

    let saved = ws.preferences_json().expect("the preferences");
    let mut fresh = workspace();
    assert!(
        !fresh.home.welcome_seen,
        "before restoring, it is new again"
    );
    fresh.restore_preferences(&saved).expect("restored");
    assert!(fresh.home.welcome_seen, "the dismissal was kept");
}

#[test]
fn an_old_preferences_file_shows_the_welcome_again() {
    let mut ws = workspace();
    ws.dismiss_welcome();
    let mut old = workspace();
    old.restore_preferences("{}").expect("an old file");
    assert!(!old.home.welcome_seen);
}
