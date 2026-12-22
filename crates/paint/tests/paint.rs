use astral_paint::{
    COMMON, Gradient, PICTURE_FLOATS, PICTURES, Rect, SHAPE_FLOATS, SHAPES, Shape, Stop, color_of,
    packed_overlay, packed_shape,
};

fn struct_floats(source: &str, name: &str) -> usize {
    let start = source
        .find(&format!("struct {name} {{"))
        .expect("the struct is declared");
    let body = &source[start..source[start..].find("};").map(|end| start + end).unwrap()];

    body.lines()
        .skip(1)
        .filter_map(|line| line.trim().strip_suffix(','))
        .map(|field| {
            let kind = field.split(':').nth(1).unwrap().trim();
            match kind {
                "vec4f" => 4,
                "Cut" => 12,
                "array<vec4f, 4>" => 16,
                other => panic!("unexpected field type {other}"),
            }
        })
        .sum()
}

#[test]
fn packing_matches_the_shader_structs() {
    assert_eq!(struct_floats(SHAPES, "Shape"), SHAPE_FLOATS);
    assert_eq!(struct_floats(PICTURES, "Picture"), PICTURE_FLOATS);
    assert!(COMMON.contains("struct Cut { clip: vec4f, radii: vec4f, hole: vec4f };"));
}

#[test]
fn packs_a_bordered_gradient_box_like_the_studio() {
    let shape = Shape {
        rect: Rect {
            left: 1.0,
            top: 2.0,
            width: 30.0,
            height: 40.0,
        },
        fill: color_of(0xFF11_2233, 0.5),
        border: 2.0,
        border_color: [1.0, 0.0, 0.0, 1.0],
        radii: [8.0; 4],
        gradient: Some(Gradient {
            angle: 90.0,
            stops: vec![
                Stop {
                    color: [0.0, 0.0, 1.0, 1.0],
                    at: 0.0,
                },
                Stop {
                    color: [0.0, 1.0, 0.0, 1.0],
                    at: 1.0,
                },
            ],
        }),
        ..Shape::default()
    };

    let packed = packed_shape(&shape);

    assert_eq!(&packed[..4], &[1.0, 2.0, 30.0, 40.0]);
    assert_eq!(packed[7], 0.5);
    assert_eq!(&packed[20..24], &[2.0, 90.0, 2.0, 0.0]);
    assert_eq!(&packed[24..28], &[0.0, 0.0, -1.0, -1.0]);
    assert_eq!(&packed[40..48], &[0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 1.0]);
    assert_eq!(&packed[56..60], &[0.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        &packed_overlay(Rect::default())[16..20],
        &[0.0, 1.0, 2.0, 0.0]
    );
}

#[cfg(feature = "gpu")]
#[test]
fn paints_a_rounded_box_and_an_overlay_on_the_gpu() {
    use astral_paint::Canvas;

    let Ok(canvas) = Canvas::new(40, 20, 1.0, [1.0, 1.0, 1.0, 1.0]) else {
        return;
    };

    canvas.shapes(&[Shape {
        rect: Rect {
            left: 0.0,
            top: 0.0,
            width: 20.0,
            height: 20.0,
        },
        fill: [1.0, 0.0, 0.0, 1.0],
        radii: [10.0; 4],
        ..Shape::default()
    }]);

    let mut overlay = vec![0u8; 40 * 20 * 4];
    let blue = (10 * 40 + 30) * 4;
    overlay[blue..blue + 4].copy_from_slice(&[0, 0, 255, 255]);
    canvas.overlay(&overlay);

    let pixels = canvas.read().unwrap();
    let at = |x: usize, y: usize| &pixels[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4];

    assert_eq!(at(10, 10), &[255, 0, 0, 255]);
    assert_eq!(at(0, 0), &[255, 255, 255, 255]);
    assert_eq!(at(30, 10), &[0, 0, 255, 255]);
    assert_eq!(at(35, 5), &[255, 255, 255, 255]);
}
