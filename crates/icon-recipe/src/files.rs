use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};

use crate::paint::{Picture, restyled};
use crate::recipe::Recipe;

fn with_every_channel(color: ColorType, pixels: Vec<u8>) -> Option<Vec<u8>> {
    match color {
        ColorType::Rgba => Some(pixels),
        ColorType::GrayscaleAlpha => Some(
            pixels
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|[gray, alpha]| [*gray, *gray, *gray, *alpha])
                .collect(),
        ),
        _ => None,
    }
}

fn opened(file: &[u8]) -> Option<Picture> {
    let mut decoder = Decoder::new(Cursor::new(file));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());

    Some(Picture {
        width: frame.width as usize,
        height: frame.height as usize,
        pixels: with_every_channel(frame.color_type, pixels)?,
    })
}

fn written(picture: &Picture) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = Encoder::new(
        &mut file,
        u32::try_from(picture.width).ok()?,
        u32::try_from(picture.height).ok()?,
    );
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&picture.pixels)
        .ok()?;

    Some(file)
}

/// Restyles a PNG file. Nothing comes back for one that can't be read or has colours of its own.
pub fn restyled_png(file: &[u8], recipe: &Recipe) -> Option<Vec<u8>> {
    written(&restyled(&opened(file)?, recipe)?)
}
