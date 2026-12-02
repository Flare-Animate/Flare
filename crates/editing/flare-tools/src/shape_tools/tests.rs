use super::*;

const RED: Rgba8 = Rgba8::new(255, 0, 0, 255);

fn fill() -> Paint {
    Paint {
        fill: RED,
        stroke: None,
    }
}

fn outlined() -> Paint {
    Paint {
        fill: RED,
        stroke: Some(Stroke::new(3.0, Rgba8::new(0, 0, 0, 255)).expect("stroke")),
    }
}

fn corners(shape: &Shape) -> usize {
    shape
        .path()
        .iter()
        .filter(|s| matches!(s, PathSegment::MoveTo(_) | PathSegment::LineTo(_)))
        .count()
}

#[test]
fn an_oval_fills_its_box_and_keeps_the_outline() {
    let shape = oval(10.0, 20.0, 40.0, 20.0, &outlined()).expect("an oval");
    assert_eq!(shape.fill(), RED);
    assert!(shape.stroke().is_some());
    // The path starts at the right-hand end of the middle: x = 10 + 40, y = 20 + 10.
    let PathSegment::MoveTo(start) = shape.path()[0] else {
        panic!("starts with a move");
    };
    assert_eq!((start.as_vec().x, start.as_vec().y), (50.0, 30.0));
}

#[test]
fn an_oval_without_size_or_with_bad_numbers_is_refused() {
    for (w, h) in [(0.0, 5.0), (5.0, -1.0)] {
        assert_eq!(oval(0.0, 0.0, w, h, &fill()), Err(ShapeToolError::NoSize));
    }
    assert_eq!(
        oval(f64::NAN, 0.0, 5.0, 5.0, &fill()),
        Err(ShapeToolError::NotFinite)
    );
    assert_eq!(
        oval(0.0, 0.0, 1.0e9, 5.0, &fill()),
        Err(ShapeToolError::NotFinite)
    );
}

#[test]
fn a_polygon_has_one_corner_a_side_and_a_star_twice_as_many() {
    let polygon = polystar((50.0, 50.0), 30.0, 5, 0.0, None, &fill()).expect("a pentagon");
    assert_eq!(corners(&polygon), 5);
    let star = polystar((50.0, 50.0), 30.0, 5, 0.0, Some(0.5), &outlined()).expect("a star");
    assert_eq!(corners(&star), 10);
    assert!(star.stroke().is_some());
}

#[test]
fn the_first_corner_points_up_and_turns_clockwise_by_the_rotation() {
    let first = |rotation| {
        let shape = polystar((0.0, 0.0), 10.0, 4, rotation, None, &fill()).expect("a square");
        let PathSegment::MoveTo(p) = shape.path()[0] else {
            panic!("starts with a move");
        };
        (p.as_vec().x, p.as_vec().y)
    };
    let (x, y) = first(0.0);
    assert!(x.abs() < 1e-9 && (y + 10.0).abs() < 1e-9, "up: {x} {y}");
    let (x, y) = first(90.0);
    assert!((x - 10.0).abs() < 1e-9 && y.abs() < 1e-9, "right: {x} {y}");
}

#[test]
fn polystar_refusals() {
    let p = |sides, radius, inner| polystar((0.0, 0.0), radius, sides, 0.0, inner, &fill());
    assert_eq!(p(2, 5.0, None), Err(ShapeToolError::Sides));
    assert_eq!(p(65, 5.0, None), Err(ShapeToolError::Sides));
    assert_eq!(p(5, 0.0, None), Err(ShapeToolError::NoRadius));
    assert_eq!(p(5, f64::INFINITY, None), Err(ShapeToolError::NotFinite));
    assert_eq!(p(5, 5.0, Some(0.0)), Err(ShapeToolError::Inner));
    assert_eq!(p(5, 5.0, Some(1.0)), Err(ShapeToolError::Inner));
    assert_eq!(p(5, 5.0, Some(f64::NAN)), Err(ShapeToolError::Inner));
}

fn click(x: f64, y: f64) -> PenClick {
    PenClick {
        at: (x, y),
        handle: None,
    }
}

#[test]
fn a_closed_pen_path_is_filled_and_an_open_one_is_a_stroked_line() {
    let triangle = [click(0.0, 0.0), click(50.0, 0.0), click(25.0, 40.0)];
    let closed = pen(&triangle, true, &fill()).expect("closed");
    assert_eq!(closed.fill(), RED);
    assert!(matches!(closed.path().last(), Some(PathSegment::Close)));
    let open = pen(&triangle, false, &outlined()).expect("open");
    assert_eq!(open.fill(), Rgba8::TRANSPARENT);
    assert!(open.stroke().is_some());
    assert!(!open.path().iter().any(|s| matches!(s, PathSegment::Close)));
}

#[test]
fn a_handle_makes_a_curve() {
    let clicks = with_handles(&[(0.0, 0.0), (50.0, 0.0)], &[(0, (20.0, 30.0))]).expect("handles");
    let shape = pen(&clicks, false, &outlined()).expect("a curve");
    assert!(
        shape
            .path()
            .iter()
            .any(|s| matches!(s, PathSegment::CubicTo(..)))
    );
    assert_eq!(
        with_handles(&[(0.0, 0.0)], &[(3, (1.0, 1.0))]),
        Err(ShapeToolError::NoSuchPoint)
    );
}

#[test]
fn a_last_click_on_the_first_point_closes_the_path() {
    let clicks = [
        click(0.0, 0.0),
        click(50.0, 0.0),
        click(25.0, 40.0),
        click(1.0, 1.0),
    ];
    let shape = pen(&clicks, false, &fill()).expect("closed by the last click");
    assert!(matches!(shape.path().last(), Some(PathSegment::Close)));
    assert_eq!(shape.fill(), RED);
    let after = [
        click(0.0, 0.0),
        click(50.0, 0.0),
        click(25.0, 40.0),
        click(1.0, 1.0),
        click(90.0, 90.0),
    ];
    assert_eq!(
        pen(&after, false, &fill()),
        Err(ShapeToolError::PointAfterClose)
    );
}

#[test]
fn pen_refusals() {
    assert_eq!(
        pen(&[click(0.0, 0.0)], false, &outlined()),
        Err(ShapeToolError::TooFewPoints)
    );
    assert_eq!(
        pen(&[click(0.0, 0.0), click(9.0, 9.0)], true, &fill()),
        Err(ShapeToolError::TooFewPoints)
    );
    assert_eq!(
        pen(&[click(0.0, 0.0), click(9.0, 9.0)], false, &fill()),
        Err(ShapeToolError::OpenNeedsStroke)
    );
    assert_eq!(
        pen(&[click(0.0, 0.0), click(f64::NAN, 9.0)], false, &outlined()),
        Err(ShapeToolError::NotFinite)
    );
    let many = vec![click(0.0, 0.0); MAX_POINTS + 1];
    assert_eq!(
        pen(&many, true, &fill()),
        Err(ShapeToolError::TooManyPoints)
    );
}
