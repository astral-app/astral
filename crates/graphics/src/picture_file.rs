use std::io::Cursor;

use image::codecs::webp::WebPEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ExtendedColorType, ImageFormat};

const SEEN_DIFFERENCE: u8 = 24;

pub fn webp(png: &[u8], width: u32) -> Option<Vec<u8>> {
    let picture = image::load_from_memory_with_format(png, ImageFormat::Png).ok()?;
    let height =
        (u64::from(picture.height()) * u64::from(width)).div_ceil(u64::from(picture.width()));
    let small = DynamicImage::ImageRgba8(imageops::resize(
        &picture.into_rgba8(),
        width,
        u32::try_from(height).ok()?,
        FilterType::Lanczos3,
    ))
    .into_rgb8();
    let mut file = Cursor::new(Vec::new());

    WebPEncoder::new_lossless(&mut file)
        .encode(
            &small,
            small.width(),
            small.height(),
            ExtendedColorType::Rgb8,
        )
        .ok()?;

    Some(file.into_inner())
}

pub fn strip(png: &[u8], from: f64, ratio: f64, width: u32) -> Option<Vec<u8>> {
    let picture = image::load_from_memory_with_format(png, ImageFormat::Png).ok()?;
    let rows = (f64::from(picture.width()) * ratio) as u32;
    let top = (f64::from(picture.height()) * from) as u32;
    let rows = rows.min(picture.height());
    let top = top.min(picture.height() - rows);
    let mut cut = Cursor::new(Vec::new());
    picture
        .crop_imm(0, top, picture.width(), rows)
        .write_to(&mut cut, ImageFormat::Png)
        .ok()?;

    webp(&cut.into_inner(), width)
}

pub fn changed_rows(before: &[u8], after: &[u8]) -> Option<(u32, u32)> {
    let [before, after] = [before, after].map(|picture| {
        image::load_from_memory(picture)
            .ok()
            .map(DynamicImage::into_rgb8)
    });
    let (before, after) = before.zip(after)?;
    let mut rows = before
        .rows()
        .zip(after.rows())
        .zip(0_u32..)
        .filter(|((before, after), _)| !before.clone().eq(after.clone()))
        .map(|(_, row)| row);
    let first = rows.next()?;

    Some((first, rows.last().unwrap_or(first)))
}

pub fn changed_pixels(before: &[u8], after: &[u8]) -> Option<usize> {
    let [before, after] = [before, after].map(|picture| {
        image::load_from_memory(picture)
            .ok()
            .map(DynamicImage::into_rgb8)
    });
    let (before, after) = before.zip(after)?;

    Some(
        before
            .pixels()
            .zip(after.pixels())
            .filter(|(before, after)| {
                before
                    .0
                    .iter()
                    .zip(after.0)
                    .any(|(before, after)| before.abs_diff(after) > SEEN_DIFFERENCE)
            })
            .count(),
    )
}

pub fn png_of(picture: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(picture).ok()?;
    let mut file = Cursor::new(Vec::new());
    picture.write_to(&mut file, ImageFormat::Png).ok()?;

    Some(file.into_inner())
}

pub fn size(picture: &[u8]) -> Option<[u32; 2]> {
    let picture = image::load_from_memory(picture).ok()?;

    Some([picture.width(), picture.height()])
}

pub fn average(picture: &[u8]) -> Option<[u8; 3]> {
    let picture = image::load_from_memory(picture).ok()?;
    let smallest = imageops::resize(&picture.into_rgb8(), 1, 1, FilterType::Triangle);

    Some(smallest.get_pixel(0, 0).0)
}
