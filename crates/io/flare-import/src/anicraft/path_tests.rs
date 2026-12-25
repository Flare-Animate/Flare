#![allow(clippy::expect_used)]

use super::*;

fn parse(data: &str) -> Result<Vec<Cmd>, String> {
    parse_with_fingerprint(data).map(|(cmds, _)| cmds)
}

#[test]
fn the_fingerprint_is_anicrafts_for_the_path_as_written() {
    // The value AniCraft writes for "M0 0L12 0L12 10L0 10Z" (warp.anicraft's `shown`).
    let (_, shown) = parse_with_fingerprint("M0 0L12 0L12 10L0 10Z").expect("parses");
    assert_eq!(shown, 5_087_690_752_193_406_963);
    // A quadratic is hashed as a quadratic, not as the cubic it is kept as.
    let (_, quad) = parse_with_fingerprint("M0 0Q5 5 10 0").expect("parses");
    let (_, cubic) = parse_with_fingerprint("M0 0C3.3333333 3.3333333 6.6666667 3.3333333 10 0")
        .expect("parses");
    assert_ne!(quad, cubic);
}

#[test]
fn absolute_commands_parse_and_a_repeated_pair_is_a_line() {
    let cmds = parse("M0 0L10 0 10 10Z").expect("parses");
    assert_eq!(
        cmds,
        vec![
            Cmd::Move([0.0, 0.0]),
            Cmd::Line([10.0, 0.0]),
            Cmd::Line([10.0, 10.0]),
            Cmd::Close,
        ]
    );
}

#[test]
fn a_quadratic_curve_becomes_the_same_cubic() {
    // From (0, 0) through control (3, 3) to (6, 0): the cubic controls sit two thirds of the way
    // from each end to the quadratic's control point.
    let cmds = parse("M0 0Q3 3 6 0").expect("parses");
    assert_eq!(cmds[1], Cmd::Cubic([2.0, 2.0], [4.0, 2.0], [6.0, 0.0]));
}

#[test]
fn numbers_may_be_signed_exponented_and_run_together() {
    let cmds = parse("M-1.5e1-2L1e-1,+3").expect("parses");
    assert_eq!(cmds[0], Cmd::Move([-15.0, -2.0]));
    assert_eq!(cmds[1], Cmd::Line([0.1, 3.0]));
}

#[test]
fn relative_and_unknown_commands_are_refused() {
    assert!(parse("M0 0l10 0").is_err(), "relative l");
    assert!(parse("M0 0A1 1 0 0 1 5 5").is_err(), "arc");
}

#[test]
fn a_non_finite_or_malformed_number_is_refused() {
    assert!(parse("M0 0L1e999 0").is_err(), "infinity");
    assert!(parse("M0 0L1..2 0").is_err(), "two points");
    assert!(parse("L1 1").is_err(), "no starting command");
    assert!(parse("M0 #").is_err(), "junk");
}

#[test]
fn a_path_over_the_command_limit_is_refused() {
    let data = format!("M0 0{}", "L1 1".repeat(MAX_PATH_COMMANDS));
    assert!(parse(&data).is_err());
}

#[test]
fn transform_applies_the_affine_in_svg_column_order() {
    let mut cmds = vec![Cmd::Move([1.0, 0.0])];
    // Scale x by 2, then translate by (5, 7): (1, 0) becomes (7, 7).
    transform(&mut cmds, [2.0, 0.0, 0.0, 1.0, 5.0, 7.0]);
    assert_eq!(cmds, vec![Cmd::Move([7.0, 7.0])]);
}
