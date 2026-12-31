use kurbo::{BezPath, Cap, Circle, Join, PathEl, Point, Shape, StrokeOpts, stroke};

use crate::drawing::Stroke;

/// Points closer to the line through their neighbours than this are the finger shaking.
const SHAKE: f64 = 3.0;

const TOLERANCE: f64 = 1.0;

fn distance_to_line(point: Point, start: Point, end: Point) -> f64 {
    let line = end - start;
    let length = line.hypot();

    if length == 0.0 {
        return point.distance(start);
    }

    (line.cross(point - start) / length).abs()
}

fn simplified(points: &[Point]) -> Vec<Point> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };

    let farthest = points
        .iter()
        .enumerate()
        .map(|(index, point)| (index, distance_to_line(*point, *first, *last)))
        .max_by(|left, right| left.1.total_cmp(&right.1));

    match farthest {
        Some((index, distance)) if distance > SHAKE && index > 0 && index + 1 < points.len() => {
            let mut kept = simplified(&points[..=index]);
            kept.pop();
            kept.extend(simplified(&points[index..]));

            kept
        }
        _ => vec![*first, *last],
    }
}

/// A smooth line that bends at the drawn points.
fn smooth(points: &[Point]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(points[0]);

    for pair in points[1..].windows(2) {
        path.quad_to(pair[0], pair[0].midpoint(pair[1]));
    }

    path.line_to(points[points.len() - 1]);

    path
}

fn is_dot(points: &[Point], pen: f64) -> bool {
    points
        .iter()
        .all(|point| point.distance(points[0]) < pen / 4.0)
}

fn inked(points: &[Point], pen: f64) -> BezPath {
    if is_dot(points, pen) {
        return Circle::new(points[0], pen / 2.0).to_path(TOLERANCE);
    }

    let style = kurbo::Stroke::new(pen)
        .with_caps(Cap::Round)
        .with_join(Join::Round);

    stroke(
        smooth(&simplified(points)),
        &style,
        &StrokeOpts::default(),
        TOLERANCE,
    )
}

/// Fonts of this kind only know curves with one control point.
fn with_simple_curves(path: &BezPath) -> BezPath {
    let mut simple = BezPath::new();
    let mut at = Point::ZERO;

    for element in path.elements() {
        match *element {
            PathEl::CurveTo(first, second, end) => {
                for (_, _, curve) in
                    kurbo::CubicBez::new(at, first, second, end).to_quads(TOLERANCE)
                {
                    simple.quad_to(curve.p1, curve.p2);
                }
            }
            element => simple.push(element),
        }

        at = element.end_point().unwrap_or(at);
    }

    simple
}

/// The shape that a pen of this width leaves on the paper.
pub(crate) fn outline(strokes: &[Stroke], pen: f64) -> BezPath {
    let mut whole = BezPath::new();

    for stroke in strokes {
        let points = stroke.points();

        if !points.is_empty() {
            whole.extend(with_simple_curves(&inked(&points, pen)));
        }
    }

    whole
}
