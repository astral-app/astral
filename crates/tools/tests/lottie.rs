use astral_graphics::lottie::Animation;

const SQUARE: &[u8] = include_bytes!("fixtures/red-square.lottie.json");
const PACKED_SQUARE: &[u8] = include_bytes!("fixtures/red-square.lottie");

fn pixel(rgba: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let start = (y * width + x) * 4;

    [
        rgba[start],
        rgba[start + 1],
        rgba[start + 2],
        rgba[start + 3],
    ]
}

#[test]
fn a_shape_layer_renders_where_the_animation_places_it() {
    let mut animation = Animation::parse(SQUARE).expect("parses");

    assert_eq!(animation.size(), (100, 100));
    assert_eq!(animation.frames(), 0.0..30.0);

    let frame = animation.render(0.0, 100, 100).expect("renders");

    assert_eq!((frame.width, frame.height), (100, 100));
    assert_eq!(pixel(&frame.rgba, 100, 50, 50), [255, 0, 0, 255]);
    assert_eq!(pixel(&frame.rgba, 100, 5, 5)[3], 0);
}

#[test]
fn frames_scale_to_fit_the_requested_size() {
    let mut animation = Animation::parse(SQUARE).expect("parses");
    let frame = animation.render(0.0, 200, 100).expect("renders");

    assert_eq!(pixel(&frame.rgba, 200, 100, 50), [255, 0, 0, 255]);
    assert_eq!(pixel(&frame.rgba, 200, 20, 50)[3], 0);
}

#[test]
fn broken_json_is_an_error() {
    assert!(Animation::parse(b"{").is_err());
}

#[test]
fn a_dotlottie_archive_loads_the_animation_its_manifest_names() {
    let mut animation = Animation::load(PACKED_SQUARE).expect("loads");
    let frame = animation.render(0.0, 100, 100).expect("renders");

    assert_eq!(animation.size(), (100, 100));
    assert_eq!(pixel(&frame.rgba, 100, 50, 50), [255, 0, 0, 255]);
}

#[test]
fn plain_json_still_loads() {
    assert_eq!(Animation::load(SQUARE).expect("loads").size(), (100, 100));
}

#[test]
fn a_dotlottie_archive_without_a_manifest_is_an_error() {
    assert!(Animation::load(b"PK\x03\x04not a zip").is_err());
}
