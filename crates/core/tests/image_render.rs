use astral_core::render::image::render;
use serde_json::json;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

fn width_of(png: &[u8]) -> u32 {
    u32::from_be_bytes(png[16..20].try_into().unwrap())
}

#[test]
fn renders_shapes_and_text_at_scale() {
    let spec = json!({
        "width": 120, "height": 40, "scale": 2, "background": 0xFF10_1010_u32,
        "items": [
            {"type": "rect", "x": 4, "y": 4, "w": 60, "h": 20, "radius": 10, "color": 0xFF58_65F2_u32, "border": 0xFFFF_FFFF_u32},
            {"type": "circle", "x": 100, "y": 20, "r": 6},
            {"type": "text", "x": 4, "y": 4, "text": "astral 你好", "width": 60, "weight": "bold", "align": "center"},
            {"type": "text", "x": 4, "y": 24, "text": "a very long line that truncates", "width": 40, "mono": true},
        ],
    });
    let png = render(&spec).expect("png");
    assert_eq!(&png[..8], PNG_SIGNATURE);
    assert_eq!(width_of(&png), 240);
    assert!(render(&json!({"width": 10})).is_none());
}

#[test]
fn measures_text_wider_as_it_grows() {
    use astral_core::lua::enums::FontWeight;
    use astral_core::render::image::measure;
    let short = measure("astral", 11.0, FontWeight::Regular, false);
    assert!(short > 0.0);
    assert!(measure("astral astral", 11.0, FontWeight::Regular, false) > short);
    assert!(measure("astral", 11.0, FontWeight::Bold, false) >= short);
}

struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn shape_value(&mut self) -> f64 {
        const EDGES: [f64; 10] = [
            0.0, -0.0, -1.0, 1.0, 0.001, -4096.0, 4096.0, 1e9, -1e300, 1e300,
        ];

        match self.next() % 3 {
            0 => EDGES[self.next() as usize % EDGES.len()],
            _ => (self.next() % 4000) as f64 / 10.0 - 200.0,
        }
    }
}

#[test]
fn shapes_with_impossible_sizes_are_skipped() {
    let shapes = json!([
        {"type": "rect", "x": 0, "y": 0, "w": -1, "h": 10},
        {"type": "rect", "x": 0, "y": 0, "w": 10, "h": -1, "radius": 4, "border": 1},
        {"type": "circle", "x": 0, "y": 0, "r": -3},
        {"type": "text", "x": 0, "y": 0, "size": -8, "width": -5, "text": "astral"},
    ]);
    let png = render(&json!({"width": 100, "height": 100, "items": shapes})).expect("png");
    assert_eq!(width_of(&png), 200);
}

#[test]
fn any_shape_can_be_drawn() {
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);

    for _ in 0..300 {
        let shapes: Vec<_> = (0..8)
            .map(|_| {
                let kind = ["rect", "circle", "text"][numbers.next() as usize % 3];
                json!({
                    "type": kind,
                    "x": numbers.shape_value(),
                    "y": numbers.shape_value(),
                    "w": numbers.shape_value(),
                    "h": numbers.shape_value(),
                    "r": numbers.shape_value(),
                    "radius": numbers.shape_value(),
                    "size": numbers.shape_value(),
                    "width": numbers.shape_value(),
                    "border": 0xFFFF_FFFF_u32,
                    "border_width": numbers.shape_value(),
                    "text": "astral",
                    "weight": "bold",
                })
            })
            .collect();
        assert!(render(&json!({"width": 40, "height": 40, "scale": 1, "items": shapes})).is_some());
    }
}
