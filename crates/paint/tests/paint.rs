use std::collections::HashMap;

use astral_layout::draw::{Gradient, Label, Scroller, Shape, Stop};
use astral_layout::space::Clip;

use astral_paint::scene::{
    Ink, LabelImage, Layer, PlacedGlyph, PlacedLabel, Scissor, Scrolled, Step, Steps, TextInk,
    place_layers, scissor_of, steps,
};

use astral_paint::{
    COMMON, Canvas, PICTURE_FLOATS, PICTURES, SHAPE_FLOATS, SHAPES, Sheet, Sheets, color_of,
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
        frame: [1.0, 2.0, 30.0, 40.0],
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
    assert_eq!(&packed_overlay([0.0; 4])[16..20], &[0.0, 1.0, 2.0, 0.0]);
}

#[cfg(feature = "readback")]
#[test]
fn paints_a_rounded_box_and_an_overlay_on_the_gpu() {
    let Ok(canvas) = Canvas::new(40, 20, 1.0, [1.0, 1.0, 1.0, 1.0]) else {
        return;
    };

    canvas.shapes(&[Shape {
        frame: [0.0, 0.0, 20.0, 20.0],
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

fn striped(side: u32, every: u32) -> Sheet {
    let premultiplied_rgba = (0..side * side)
        .flat_map(|place| {
            let shade = if (place % side).is_multiple_of(every) {
                255
            } else {
                0
            };

            [shade, shade, shade, 255]
        })
        .collect();

    Sheet {
        width: side,
        height: side,
        premultiplied_rgba,
    }
}

#[test]
fn a_picture_drawn_small_keeps_its_fine_lines() {
    let Ok(canvas) = Canvas::new(8, 8, 1.0, [0.0, 0.0, 0.0, 1.0]) else {
        return;
    };

    let frame = [0.0, 0.0, 8.0, 8.0];
    let source = "stripes".to_owned();

    let steps = Steps {
        list: vec![Step {
            layer: 0,
            bounds: frame,
            first: 0,
            count: 1,
            ink: Ink::Picture(source.clone()),
        }],
        boxes: Vec::new(),
        pictures: packed_overlay(frame).to_vec(),
    };

    let sheets = Sheets {
        pictures: HashMap::from([(source, striped(64, 8))]),
        ..Sheets::default()
    };

    canvas.scene(steps, &[Layer::default()], &sheets);

    let pixels = canvas.read().unwrap();
    let shades = pixels.chunks(4).map(|pixel| pixel[0]);

    assert!(
        shades.clone().all(|shade| (16..64).contains(&shade)),
        "{:?}",
        shades.collect::<Vec<_>>()
    );
}

#[derive(Default)]
struct Ribbon {
    glyphs: Option<Vec<PlacedGlyph>>,
    images: Vec<LabelImage>,
}

impl TextInk for Ribbon {
    fn glyphs(&mut self, _: &Label, _: [f32; 4]) -> Option<Vec<PlacedGlyph>> {
        self.glyphs.clone()
    }

    fn label(&mut self, _: &Label, frame: [f32; 4], _: f32) -> Option<PlacedLabel> {
        Some(PlacedLabel {
            page: 1,
            uv: [0.0, 0.0, 0.5, 0.5],
            size: [frame[2], frame[3]],
            images: self.images.clone(),
        })
    }

    fn source(&mut self, uri: &str) -> Option<String> {
        (!uri.is_empty()).then(|| format!("https://pictures/{uri}"))
    }
}

fn filled(x: f32) -> Shape {
    Shape {
        frame: [x, 0.0, 10.0, 10.0],
        fill: [1.0; 4],
        ..Shape::default()
    }
}

fn worded() -> Shape {
    Shape {
        frame: [5.0, 6.0, 40.0, 20.0],
        label: serde_json::from_value(serde_json::json!({
            "text": "hi", "runs": [], "color": [1.0, 1.0, 1.0, 1.0], "size": 16.0, "weight": 400.0,
            "line_height": null, "max_lines": null, "indent": 0.0, "align": "left",
        }))
        .unwrap(),
        ..Shape::default()
    }
}

#[test]
fn boxes_next_to_each_other_are_drawn_together() {
    let shapes = [
        filled(0.0),
        filled(20.0),
        Shape {
            hole: true,
            ..filled(40.0)
        },
        Shape {
            scroller: Some(0),
            ..filled(60.0)
        },
    ];
    let drawn = steps(&shapes, &[], &mut Ribbon::default(), 1.0);
    let runs: Vec<_> = drawn
        .list
        .iter()
        .map(|step| (step.layer, step.first, step.count, step.ink.clone()))
        .collect();

    assert_eq!(
        runs,
        [
            (0, 0, 2, Ink::Box),
            (0, 2, 1, Ink::Hole),
            (1, 3, 1, Ink::Box)
        ]
    );
    assert_eq!(drawn.list[0].bounds, [0.0, 0.0, 30.0, 10.0]);
    assert_eq!(drawn.boxes.len(), 4 * SHAPE_FLOATS);
}

#[test]
fn a_field_being_edited_and_an_empty_shape_are_left_out() {
    let field = Shape {
        field: Some("0.1".to_owned()),
        ..filled(0.0)
    };

    let hidden = ["0.1".to_owned()];

    assert!(
        steps(
            &[field, Shape::default()],
            &hidden,
            &mut Ribbon::default(),
            1.0
        )
        .list
        .is_empty()
    );
}

#[test]
fn plain_text_draws_glyphs_and_other_text_a_label_with_its_pictures() {
    let glyph = PlacedGlyph {
        frame: [5.0, 6.0, 8.0, 9.0],
        uv: [0.0; 4],
        color: [1.0; 4],
    };

    let mut plain = Ribbon {
        glyphs: Some(vec![glyph, glyph]),
        ..Ribbon::default()
    };

    let mut rich = Ribbon {
        images: vec![LabelImage {
            uri: "cat.png".to_owned(),
            tint: None,
            frame: [1.0, 2.0, 16.0, 16.0],
        }],
        ..Ribbon::default()
    };

    let glyphs = steps(&[worded()], &[], &mut plain, 1.0);
    let label = steps(&[worded()], &[], &mut rich, 1.0);

    assert_eq!(glyphs.list.len(), 1);
    assert_eq!(
        (glyphs.list[0].count, &glyphs.list[0].ink),
        (2, &Ink::Glyphs)
    );
    assert_eq!(label.list[0].ink, Ink::Label(1));
    assert_eq!(
        label.sources().collect::<Vec<_>>(),
        ["https://pictures/cat.png"]
    );
    assert_eq!(
        &label.pictures[PICTURE_FLOATS..PICTURE_FLOATS + 4],
        &[6.0, 8.0, 16.0, 16.0]
    );
}

fn scroller(parent: Option<usize>, viewport: [f32; 4], offset: [f32; 2]) -> Scroller {
    Scroller {
        path: String::new(),
        parent,
        order: 0,
        viewport,
        clip: None,
        offset,
        max: [0.0; 2],
    }
}

fn at(offset: [f32; 2]) -> Scrolled {
    Scrolled {
        offset,
        ..Scrolled::default()
    }
}

#[test]
fn a_stretched_list_keeps_its_edge_and_carries_the_lists_inside_it() {
    let scrollers = [
        scroller(None, [0.0, 100.0, 300.0, 400.0], [0.0, 0.0]),
        scroller(Some(0), [0.0, 200.0, 300.0, 100.0], [0.0, 0.0]),
    ];

    let inner_clip = |amount: f32| {
        let list = Scrolled {
            offset: [0.0, 0.0],
            stretch: [0.0, amount],
        };

        let layers = place_layers(&scrollers, &[list], 1.0);

        assert_eq!(layers[1].clip, Some([0.0, 100.0, 300.0, 400.0]));
        assert_eq!(layers[2].stretch, layers[1].stretch);

        let stretch = layers[1].stretch.unwrap();
        let whole = stretch.place([0.0, 100.0, 300.0, 400.0]);

        (whole, layers[2].clip.unwrap())
    };

    let (from_start, below) = inner_clip(0.03);
    let (from_end, above) = inner_clip(-0.03);

    assert!((from_start[1] - 100.0).abs() < 0.01);
    assert!(from_start[1] + from_start[3] > 505.0);
    assert!((from_end[1] + from_end[3] - 500.0).abs() < 0.01);
    assert!(from_end[1] < 95.0);
    assert!(below[1] > 300.0 && below[3] > 100.0);
    assert!(above[1] < 300.0 && above[3] > 100.0);
}

#[cfg(feature = "readback")]
#[test]
fn the_gpu_stretches_a_list_as_its_layer_says() {
    let Ok(canvas) = Canvas::new(8, 100, 1.0, [0.0, 0.0, 0.0, 1.0]) else {
        return;
    };

    let row = Shape {
        frame: [0.0, 80.0, 8.0, 10.0],
        fill: [1.0; 4],
        scroller: Some(0),
        ..Shape::default()
    };

    let drawn = steps(&[row], &[], &mut Ribbon::default(), 1.0);
    let list = scroller(None, [0.0, 0.0, 8.0, 100.0], [0.0, 0.0]);

    let pulled = Scrolled {
        stretch: [0.0, 0.2],
        ..Scrolled::default()
    };

    let layers = place_layers(&[list], &[pulled], 1.0);
    let [_, top, _, height] = layers[1].stretch.unwrap().place([0.0, 80.0, 8.0, 10.0]);

    canvas.scene(drawn, &layers, &Sheets::default());

    let pixels = canvas.read().unwrap();
    let lit = |y: f32| pixels[(y as usize * 8 + 4) * 4] > 200;

    assert!(top > 88.0 && top + height > 100.0, "{top} {height}");
    assert!(!lit(top - 2.0));
    assert!(lit(top + 2.0));
    assert!(lit(99.0));
}

#[test]
fn a_scroller_inside_another_moves_with_it_and_stays_inside() {
    let rounded = Clip {
        frame: [0.0, 100.0, 300.0, 400.0],
        radii: [16.0; 4],
        hole: None,
    };

    let scrollers = [
        Scroller {
            clip: Some(rounded),
            ..scroller(None, [0.0, 100.0, 300.0, 400.0], [0.0, 0.0])
        },
        scroller(Some(0), [0.0, 380.0, 300.0, 100.0], [10.0, 0.0]),
    ];
    let layers = place_layers(&scrollers, &[at([0.0, 30.2]), at([10.0, 0.0])], 2.0);

    assert_eq!(layers.len(), 3);
    assert_eq!(layers[1].shift, [0.0, 70.0]);
    assert_eq!(layers[2].clip, Some([0.0, 450.0, 300.0, 50.0]));
    assert_eq!(layers[2].mask.unwrap().radii, [16.0; 4]);
}

#[test]
fn half_pixels_snap_the_same_way_on_both_sides_of_zero() {
    let scroller = scroller(None, [0.0, 100.25, 300.0, 400.0], [0.0, 0.0]);

    let shift_at = |offset| {
        place_layers(std::slice::from_ref(&scroller), &[at([0.0, offset])], 2.0)[1].shift[1]
    };

    assert_eq!(shift_at(300.0), -199.5);
    assert_eq!(shift_at(0.0), 100.5);
}

#[test]
fn a_scissor_covers_whole_pixels_and_vanishes_off_screen() {
    let screen = [100.0, 100.0];

    let clipped = |clip| {
        let layer = astral_paint::scene::Layer {
            clip: Some(clip),
            ..Default::default()
        };

        scissor_of(&layer, screen, [150, 150], 1.5)
    };

    assert_eq!(
        clipped([10.3, 0.0, 20.0, 200.0]),
        Some(Scissor {
            left: 15,
            top: 0,
            width: 31,
            height: 150
        })
    );
    assert_eq!(clipped([120.0, 0.0, 20.0, 20.0]), None);
}
