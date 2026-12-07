use super::*;

#[test]
fn a_plain_number_is_itself() {
    assert_eq!(evaluate("640"), Ok(640.0));
    assert_eq!(evaluate(" -12.5 "), Ok(-12.5));
    assert_eq!(evaluate(".5"), Ok(0.5));
    assert_eq!(evaluate("1.5e3"), Ok(1500.0));
    assert_eq!(evaluate("2E-1"), Ok(0.2));
}

#[test]
fn sums_follow_the_usual_order() {
    assert_eq!(evaluate("1280/2"), Ok(640.0));
    assert_eq!(evaluate("1280 / 2 - 50"), Ok(590.0));
    assert_eq!(evaluate("2 + 3 * 4"), Ok(14.0));
    assert_eq!(evaluate("(2 + 3) * 4"), Ok(20.0));
    assert_eq!(evaluate("10 - 4 - 3"), Ok(3.0), "minus runs left to right");
    assert_eq!(evaluate("100 / 10 / 2"), Ok(5.0));
    assert_eq!(evaluate("2 ^ 3 ^ 2"), Ok(512.0), "a power binds right");
    assert_eq!(evaluate("-2 ^ 2"), Ok(4.0), "a sign belongs to its number");
    assert_eq!(evaluate("3 * -2"), Ok(-6.0));
    assert_eq!(evaluate("--4"), Ok(4.0));
}

#[test]
fn the_signs_that_look_like_operators_are_read_as_them() {
    assert_eq!(evaluate("6 × 7"), Ok(42.0));
    assert_eq!(evaluate("84 ÷ 2"), Ok(42.0));
    assert_eq!(evaluate("−5 + 1"), Ok(-4.0));
}

#[test]
fn the_unit_a_field_shows_may_be_typed_after_it() {
    assert_eq!(evaluate("90°"), Ok(90.0));
    assert_eq!(evaluate("360/8°"), Ok(45.0));
    assert_eq!(evaluate("50%"), Ok(50.0));
    assert_eq!(evaluate("1280/2 px"), Ok(640.0));
    assert_eq!(evaluate("10 px px"), Err(ArithmeticError::Unexpected('p')));
}

#[test]
fn what_is_not_a_sum_is_refused_and_says_why() {
    assert_eq!(evaluate(""), Err(ArithmeticError::Empty));
    assert_eq!(evaluate("   "), Err(ArithmeticError::Empty));
    assert_eq!(evaluate("°"), Err(ArithmeticError::Empty));
    assert_eq!(evaluate("2 +"), Err(ArithmeticError::Unfinished));
    assert_eq!(evaluate("(2 + 3"), Err(ArithmeticError::Unclosed));
    assert_eq!(evaluate("2 + 3)"), Err(ArithmeticError::Unexpected(')')));
    assert_eq!(evaluate("2 x 3"), Err(ArithmeticError::Unexpected('x')));
    assert_eq!(evaluate("1.2.3"), Err(ArithmeticError::Unexpected('.')));
    assert_eq!(evaluate("1e"), Err(ArithmeticError::Unexpected('e')));
    assert_eq!(evaluate("abc"), Err(ArithmeticError::Unexpected('a')));
}

#[test]
fn a_result_that_is_not_finite_is_an_error() {
    assert_eq!(evaluate("1/0"), Err(ArithmeticError::NotFinite));
    assert_eq!(evaluate("0/0"), Err(ArithmeticError::NotFinite));
    assert_eq!(evaluate("10^400"), Err(ArithmeticError::NotFinite));
}

#[test]
fn long_or_deep_text_is_bounded() {
    let long = "1+".repeat(MAX_EXPRESSION_CHARS) + "1";
    assert_eq!(evaluate(&long), Err(ArithmeticError::TooLong));
    let deep = "(".repeat(MAX_DEPTH + 1) + "1" + &")".repeat(MAX_DEPTH + 1);
    assert_eq!(evaluate(&deep), Err(ArithmeticError::TooDeep));
    let signs = "-".repeat(MAX_DEPTH + 1) + "1";
    assert_eq!(evaluate(&signs), Err(ArithmeticError::TooDeep));
    let fits = "(".repeat(MAX_DEPTH) + "1" + &")".repeat(MAX_DEPTH);
    assert_eq!(evaluate(&fits), Ok(1.0));
    let powers = vec!["2"; 40].join("^");
    assert!(
        evaluate(&powers).is_err(),
        "a tower of powers is bounded too"
    );
}
