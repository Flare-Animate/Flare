use super::*;

#[test]
fn the_tours_are_listed_in_a_language_and_one_by_id() {
    let all = json(&["tour"]);
    let all = all.as_array().expect("tours");
    assert_eq!(all[0]["id"], "welcome");
    assert!(all.len() >= 8);
    let draw = json(&["tour", "draw", "--language", "de"]);
    assert_eq!(draw[0]["steps"][0]["target"], "tool.pencil");
    assert_eq!(draw[0]["steps"][0]["done"], "tool.pencil");
    let english = json(&["tour", "draw"]);
    assert_ne!(
        draw[0]["title"], english[0]["title"],
        "German is not English"
    );
}

#[test]
fn an_unknown_tour_or_language_is_refused() {
    assert!(!run(&["tour", "nonsense"]).status.success());
    assert!(!run(&["tour", "draw", "--language", "xx"]).status.success());
}
