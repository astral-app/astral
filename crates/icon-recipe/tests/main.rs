use astral_icon_recipe::{Fill, Inside, Picture, Recipe, Shadow, restyled};

const SIZE: usize = 48;
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const CLEAR: [u8; 4] = [0; 4];

fn color(text: &str) -> String {
    text.to_owned()
}

fn plain(text: &str) -> Recipe {
    Recipe {
        fill: Fill {
            from: color(text),
            to: None,
            angle: 0.0,
        },
        thicker: None,
        pixels: None,
        inside: None,
        shadow: None,
    }
}

fn picture(pixel_at: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
    Picture {
        width: SIZE,
        height: SIZE,
        pixels: (0..SIZE * SIZE)
            .flat_map(|index| pixel_at(index % SIZE, index / SIZE))
            .collect(),
    }
}

fn at(picture: &Picture, column: usize, row: usize) -> [u8; 4] {
    let start = (row * picture.width + column) * 4;

    picture.pixels[start..start + 4]
        .try_into()
        .expect("a pixel has four channels")
}

/// A white frame around an empty middle.
fn frame() -> Picture {
    picture(|column, row| {
        let is_within =
            |low: usize, high: usize| (low..high).contains(&column) && (low..high).contains(&row);

        if is_within(12, 36) && !is_within(16, 32) {
            [255; 4]
        } else {
            CLEAR
        }
    })
}

#[test]
fn a_fill_goes_from_one_color_to_the_other() {
    let recipe = Recipe {
        fill: Fill {
            from: color("#FF0000"),
            to: Some(color("#0000FF")),
            angle: 90.0,
        },
        ..plain("#000000")
    };

    let drawn = restyled(&frame(), &recipe).expect("the frame has one color");

    assert_eq!(at(&drawn, 24, 12), RED);
    assert_eq!(at(&drawn, 24, 35), BLUE);
    assert_eq!(at(&drawn, 24, 24), CLEAR);
}

#[test]
fn only_closed_areas_get_the_second_color() {
    let recipe = Recipe {
        inside: Some(Inside {
            color: color("#00FF00"),
        }),
        ..plain("#FF0000")
    };

    let drawn = restyled(&frame(), &recipe).expect("the frame has one color");

    assert_eq!(at(&drawn, 24, 24), GREEN);
    assert_eq!(at(&drawn, 24, 13), RED);
    assert_eq!(at(&drawn, 5, 5), CLEAR);
}

#[test]
fn a_shadow_lies_under_the_shape() {
    let recipe = Recipe {
        shadow: Some(Shadow {
            color: color("#0000FF"),
            x: 1.0,
            y: 1.0,
            blur: 0.0,
        }),
        ..plain("#FF0000")
    };

    let drawn = restyled(&frame(), &recipe).expect("the frame has one color");

    assert_eq!(at(&drawn, 36, 24), BLUE);
    assert_eq!(at(&drawn, 13, 24), RED);
}

#[test]
fn thicker_lines_grow_by_that_many_points() {
    let recipe = Recipe {
        thicker: Some(1.0),
        ..plain("#FF0000")
    };

    let drawn = restyled(&frame(), &recipe).expect("the frame has one color");

    assert_eq!(at(&drawn, 10, 24), RED);
    assert_eq!(at(&drawn, 8, 24), CLEAR);
}

#[test]
fn an_icon_that_fills_its_picture_gets_smaller_to_leave_room() {
    let full = picture(|_, _| [255; 4]);

    let recipe = Recipe {
        thicker: Some(1.0),
        shadow: Some(Shadow {
            color: color("#0000FF"),
            x: 0.0,
            y: 2.0,
            blur: 0.0,
        }),
        ..plain("#FF0000")
    };

    let drawn = restyled(&full, &recipe).expect("the picture has one color");

    assert_eq!(at(&drawn, 24, 24), RED);
    assert_eq!(at(&drawn, 24, SIZE - 2), BLUE);
}

#[test]
fn squares_are_either_full_or_empty() {
    let round = picture(|column, row| {
        let distance = (column as f32 - 23.5).hypot(row as f32 - 23.5);
        [
            255,
            255,
            255,
            ((20.0 - distance).clamp(0.0, 1.0) * 255.0) as u8,
        ]
    });

    let recipe = Recipe {
        pixels: Some(12),
        ..plain("#FF0000")
    };

    let drawn = restyled(&round, &recipe).expect("the circle has one color");

    for row in 0..SIZE {
        for column in 0..SIZE {
            let corner = at(&drawn, column / 4 * 4, row / 4 * 4);
            assert_eq!(at(&drawn, column, row), corner);
            assert!(corner == RED || corner == CLEAR);
        }
    }
}

#[test]
fn pictures_with_colors_of_their_own_and_empty_ones_stay_as_they_are() {
    let flag = picture(|column, _| if column < 24 { RED } else { BLUE });

    let connected = picture(|_, _| GREEN);

    assert_eq!(restyled(&flag, &plain("#00FF00")), None);
    assert_eq!(restyled(&connected, &plain("#FF0000")), None);
    assert_eq!(restyled(&picture(|_, _| CLEAR), &plain("#00FF00")), None);
}

#[test]
fn recipes_say_what_is_out_of_range() {
    let too_thick = Recipe {
        thicker: Some(9.0),
        ..plain("#FF0000")
    };

    let too_fine = Recipe {
        pixels: Some(4),
        ..plain("#FF0000")
    };

    assert!(
        too_thick
            .check()
            .is_err_and(|problem| problem.contains("thicker"))
    );
    assert!(
        too_fine
            .check()
            .is_err_and(|problem| problem.contains("pixels"))
    );
    assert!(plain("#FF0000").check().is_ok());
}

#[cfg(feature = "png")]
#[test]
fn a_file_with_one_gray_channel_is_restyled_too() {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, 24, 24);
    encoder.set_color(png::ColorType::GrayscaleAlpha);
    let pixels: Vec<u8> = (0..24 * 24)
        .flat_map(|index| {
            [
                255,
                if (8..16).contains(&(index % 24)) {
                    255
                } else {
                    0
                },
            ]
        })
        .collect();
    encoder
        .write_header()
        .expect("the header")
        .write_image_data(&pixels)
        .expect("the pixels");

    let restyled = astral_icon_recipe::restyled_png(&file, &plain("#FF0000")).expect("a picture");
    let mut reader = png::Decoder::new(std::io::Cursor::new(restyled))
        .read_info()
        .expect("a readable file");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    reader.next_frame(&mut pixels).expect("the picture");

    let middle = (12 * 24 + 12) * 4;
    assert_eq!(pixels[middle..middle + 4], RED);
    assert!(astral_icon_recipe::restyled_png(b"nothing", &plain("#FF0000")).is_none());
}
