use astral_core::render::convert::{to_png, to_rgba};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

fn bmp(width: u32, height: u32) -> Vec<u8> {
    let row = (width * 3).div_ceil(4) * 4;
    let pixels = row * height;
    let mut data = Vec::new();
    data.extend_from_slice(b"BM");
    data.extend_from_slice(&(54 + pixels).to_le_bytes());
    data.extend_from_slice(&[0; 4]);
    data.extend_from_slice(&54u32.to_le_bytes());
    data.extend_from_slice(&40u32.to_le_bytes());
    data.extend_from_slice(&width.to_le_bytes());
    data.extend_from_slice(&height.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&24u16.to_le_bytes());
    data.extend_from_slice(&[0; 24]);
    data.extend(std::iter::repeat_n(0x7f, pixels as usize));

    data
}

#[test]
fn renders_an_svg_at_twice_its_size() {
    let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="200" height="120"><rect width="200" height="120" fill="#5865F2"/><script>alert(1)</script></svg>"##;
    let converted = to_png(svg).expect("png");
    assert_eq!(&converted.data[..8], PNG_SIGNATURE);
    assert_eq!((converted.width, converted.height), (400, 240));
}

fn drawn_pixels(png: &[u8]) -> usize {
    image::load_from_memory(png)
        .expect("decoded")
        .to_rgba8()
        .pixels()
        .filter(|pixel| pixel[3] > 0)
        .count()
}

#[test]
fn draws_svg_text_with_the_system_font() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40"><text x="4" y="30" font-family="Some Missing Font" font-size="28" fill="#fff">SVG</text></svg>"##;
    let converted = to_png(svg).expect("png");
    assert!(drawn_pixels(&converted.data) > 100);
}

#[test]
fn decodes_a_bitmap() {
    let converted = to_png(&bmp(3, 2)).expect("png");
    assert_eq!(&converted.data[..8], PNG_SIGNATURE);
    assert_eq!((converted.width, converted.height), (3, 2));
}

#[test]
fn refuses_what_it_cannot_read() {
    assert!(to_png(b"not an image").is_none());
    assert!(to_png(b"<svg").is_none());
}

fn encoded(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let picture =
        image::RgbaImage::from_pixel(width, height, image::Rgba([0xFF, 0x00, 0x80, 0xFF]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(picture)
        .to_rgb8()
        .write_to(&mut std::io::Cursor::new(&mut bytes), format)
        .expect("encoded");

    bytes
}

#[test]
fn reads_png_pixels_scaled_to_the_requested_side() {
    let pixels = to_rgba(&encoded(64, 32, image::ImageFormat::Png), 16).expect("pixels");
    assert_eq!((pixels.width, pixels.height), (16, 8));
    assert_eq!(pixels.data.len(), 16 * 8 * 4);
    assert_eq!(&pixels.data[..4], &[0xFF, 0x00, 0x80, 0xFF]);
}

#[test]
fn reads_jpeg_and_gif_pixels() {
    for format in [image::ImageFormat::Jpeg, image::ImageFormat::Gif] {
        let pixels = to_rgba(&encoded(4, 4, format), 256).expect("pixels");
        assert_eq!((pixels.width, pixels.height), (4, 4));
        assert!(pixels.data[0] > 0xE0 && pixels.data[1] < 0x20, "{format:?}");
    }
}

#[test]
fn reads_no_pixels_from_text() {
    assert!(to_rgba(b"not an image", 32).is_none());
}

const SMALL_JPEG_XL: &[u8] = &[
    0xff, 0x0a, 0x01, 0x41, 0x24, 0x08, 0x00, 0x01, 0x00, 0x6c, 0x00, 0x4b, 0x18, 0x8b, 0x15, 0x00,
    0xd4, 0x88, 0xf1, 0xee, 0x62, 0xbc, 0x3b, 0x80, 0x88, 0x40, 0x3f, 0x01, 0x10, 0xb4, 0xaa, 0xd4,
    0x78, 0x36, 0x4a, 0xf8, 0x28, 0x05,
];

#[test]
fn decodes_jpeg_xl() {
    let converted = to_png(SMALL_JPEG_XL).expect("png");
    assert_eq!(&converted.data[..8], PNG_SIGNATURE);
    assert_eq!((converted.width, converted.height), (12, 8));
}

const PHOTO_SIZED_JPEG_XL: &[u8] = include_bytes!("data/images/photo-sized.jxl");

#[test]
fn converts_a_photo_sized_jpeg_xl() {
    let converted = to_png(PHOTO_SIZED_JPEG_XL).expect("png");
    assert_eq!(&converted.data[..8], PNG_SIGNATURE);
    assert_eq!((converted.width, converted.height), (4032, 3024));
}

#[test]
fn shrinks_a_photo_sized_jpeg_xl_to_small_pixels() {
    let pixels = to_rgba(PHOTO_SIZED_JPEG_XL, 64).expect("pixels");
    assert_eq!((pixels.width, pixels.height), (64, 48));
    let centre = &pixels.data[(24 * 64 + 32) * 4..][..4];
    assert!(
        centre[0].abs_diff(88) < 8 && centre[1].abs_diff(101) < 8 && centre[2].abs_diff(242) < 8,
        "{centre:?}"
    );
    assert_eq!(centre[3], 255);
}
