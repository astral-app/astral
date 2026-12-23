use astral_layout::draw::{Drawing, draw};
use astral_layout::layers::{Layers, Waste, layers};
use astral_layout::{Request, layout};
use serde_json::{Value, json};

const SCREEN: f32 = 100.0;

fn drawn(children: Value) -> Drawing {
    let request: Request = serde_json::from_value(json!({
        "width": SCREEN,
        "height": SCREEN,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": children },
    }))
    .expect("request");

    draw(&request.tree, &layout(&request))
}

fn taken_apart(children: Value) -> Layers {
    layers(&drawn(children), [SCREEN, SCREEN], &[])
}

fn boxed(left: u32, top: u32, side: u32, background: &str) -> Value {
    json!({ "kind": "view", "props": {
        "absolute": true, "margin": [left, top, 0, 0], "width": side, "height": side, "background": background,
    } })
}

fn with(mut node: Value, name: &str, value: Value) -> Value {
    node["props"][name] = value;
    node
}

#[test]
fn overlapping_shapes_stack_and_neighbours_share_a_plane() {
    let found = taken_apart(json!([
        boxed(0, 0, 40, "#ff0000ff"),
        boxed(20, 20, 40, "#00ff00ff"),
        boxed(60, 0, 20, "#0000ffff"),
    ]));

    assert_eq!(found.planes, [vec![0, 2], vec![1]]);
    assert_eq!(found.paths, ["0", "1", "2"]);
    assert_eq!(found.wasted, []);
}

#[test]
fn a_shape_under_an_opaque_one_is_wasted() {
    let found = taken_apart(json!([
        boxed(10, 10, 20, "#ff0000ff"),
        boxed(0, 0, 60, "#00ff00ff"),
    ]));

    assert_eq!(found.wasted.len(), 1);
    assert_eq!(found.wasted[0].path, "0");
    assert_eq!(found.wasted[0].frame, [10.0, 10.0, 20.0, 20.0]);
    assert_eq!(found.wasted[0].why, Waste::Covered { by: 1 });
}

#[test]
fn a_cover_that_lets_something_through_wastes_nothing() {
    let covers = [
        boxed(0, 0, 60, "#00ff0080"),
        with(boxed(0, 0, 60, "#00ff00ff"), "opacity", json!(0.5)),
        with(boxed(0, 0, 60, "#00ff00ff"), "rotation", json!(10)),
        with(boxed(0, 0, 60, "#00ff00ff"), "radius", json!(30)),
    ];

    for cover in covers {
        let found = taken_apart(json!([boxed(2, 2, 20, "#ff0000ff"), cover]));

        assert_eq!(found.wasted, [], "{cover}");
    }
}

#[test]
fn unseen_shapes_say_why() {
    let clipping = json!({ "kind": "view", "props": {
        "absolute": true, "margin": [0, 0, 0, 0], "width": 30, "height": 30, "clip": true,
    }, "children": [boxed(50, 0, 10, "#ff0000ff")] });
    let found = taken_apart(json!([clipping, boxed(150, 0, 10, "#ff0000ff")]));
    let reasons: Vec<_> = found
        .wasted
        .iter()
        .map(|wasted| (wasted.path.as_str(), &wasted.why))
        .collect();

    assert_eq!(
        reasons,
        [("0.0", &Waste::Clipped), ("1", &Waste::OffScreen)]
    );
}

#[test]
fn scrolled_content_counts_where_it_shows() {
    let drawing = drawn(json!([
        { "kind": "scroll", "props": { "height": 50 }, "children": [
            { "kind": "view", "props": { "height": 50, "background": "#ff0000ff" } },
            { "kind": "view", "props": { "height": 50, "background": "#00ff00ff" } },
        ] },
    ]));
    let clipped = |offset: f32| {
        let found = layers(&drawing, [SCREEN, SCREEN], &[[0.0, offset]]);

        found
            .wasted
            .into_iter()
            .map(|wasted| wasted.path)
            .collect::<Vec<_>>()
    };

    assert_eq!(clipped(0.0), ["0.1"]);
    assert_eq!(clipped(50.0), ["0.0"]);
}

#[test]
fn overdraw_counts_paints_per_place() {
    let twice = taken_apart(json!([
        boxed(0, 0, 100, "#ff0000ff"),
        boxed(0, 0, 100, "#00ff0080"),
    ]));
    let half = taken_apart(json!([with(
        boxed(0, 0, 100, "#ff0000ff"),
        "height",
        json!(48)
    )]));

    assert!((twice.overdraw - 2.0).abs() < f32::EPSILON);
    assert_eq!(twice.heat.columns, 25);
    assert!((half.overdraw - 0.48).abs() < 0.001);
}

#[test]
fn sheets_and_their_scrims_name_the_sheet() {
    let drawing = drawn(json!([
        boxed(0, 0, 100, "#ff0000ff"),
        { "kind": "sheet", "props": {
            "scrimColor": "#00000080", "handleColor": "#ffffffff", "background": "#202024ff",
        }, "children": [boxed(0, 0, 10, "#00ff00ff")] },
    ]));

    assert!(drawing.shapes.iter().all(|shape| !shape.path.is_empty()));
}
