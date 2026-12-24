use core::ffi::c_int;
use std::io::{Read, Write};

use super::resource::Resource;
use crate::api::{self as lua, Outcome};
use crate::handle::Lua;

const MAX_PIXELS: usize = 16 << 20;
const TOO_LARGE: &str = "canvas is too large";
const OUT_OF_BOUNDS: &str = "out of bounds";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const FILTER_NONE: u8 = 0;
const FILTER_SUB: u8 = 1;
const FILTER_UP: u8 = 2;
const FILTER_AVERAGE: u8 = 3;
const FILTER_PAETH: u8 = 4;
const BMP_HEADER: u32 = 54;
const BMP_INFO: u32 = 40;
const DEFAULT_COMPRESSION: i64 = 6;

/// Compressed data never unpacks to more than this many times its size.
const LARGEST_RATIO: usize = 1032;

const BLANK_PIXELS_PER_STEP: usize = 64;
const READ_STEPS: usize = 16;
const SCALE_STEPS: usize = 8;
const WRITE_PNG_STEPS: usize = 64;
const TEXT_STEPS: usize = 8;
const PLAIN_TEXT_BYTES: usize = 2;
const COLOR_TEXT_BYTES: usize = 16;
const QR_STEPS: usize = 1 << 12;
const QR_STEPS_PER_BYTE: usize = 128;
const CANVAS: Resource<Canvas> = Resource::new("astral:canvas", "canvas");

type Color = [u8; 3];

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color>,
}

fn color(value: i64) -> Color {
    let [.., red, green, blue] = value.to_be_bytes();
    [red, green, blue]
}

/// The bytes of one row of a BMP with 24 bits per pixel, which always fills whole words.
fn bmp_stride(width: usize) -> usize {
    (width * 3).next_multiple_of(4)
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Result<Canvas, String> {
        let count = width
            .checked_mul(height)
            .filter(|count| (*count).max(width).max(height) <= MAX_PIXELS)
            .ok_or_else(|| TOO_LARGE.to_owned())?;

        Ok(Canvas {
            width,
            height,
            pixels: vec![[0; 3]; count],
        })
    }

    fn index(&self, x: i64, y: i64) -> Result<usize, String> {
        match (usize::try_from(x), usize::try_from(y)) {
            (Ok(x), Ok(y)) if x < self.width && y < self.height => Ok(x + y * self.width),
            _ => Err(OUT_OF_BOUNDS.to_owned()),
        }
    }

    fn bytes(&self) -> usize {
        self.pixels.capacity() * size_of::<Color>()
    }

    pub fn scaled(&self, factor: usize) -> Result<Canvas, String> {
        let width = self.width.saturating_mul(factor);
        let height = self.height.saturating_mul(factor);
        let mut scaled = Canvas::new(width, height)?;

        let source =
            |at: usize, full: usize, size: usize| (at as f64 / full as f64 * size as f64) as usize;

        for y in 0..height {
            let row = source(y, height, self.height) * self.width;

            for x in 0..width {
                scaled.pixels[x + y * width] = self.pixels[row + source(x, width, self.width)];
            }
        }

        Ok(scaled)
    }

    pub fn to_bmp(&self) -> Vec<u8> {
        let stride = bmp_stride(self.width);
        let size = (stride * self.height) as u32;
        let mut out = b"BM".to_vec();

        for value in [BMP_HEADER + size, 0, BMP_HEADER, BMP_INFO] {
            out.extend(value.to_le_bytes());
        }

        out.extend((self.width as i32).to_le_bytes());
        out.extend((-(self.height as i32)).to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(24u16.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend([0; 16]);

        for row in self.pixels.chunks_exact(self.width.max(1)) {
            for [red, green, blue] in row {
                out.extend([blue, green, red]);
            }

            out.resize(out.len() + stride - self.width * 3, 0);
        }

        out
    }

    pub fn from_bmp(data: &[u8]) -> Option<Canvas> {
        let word = |at: usize| {
            data.get(at..at + 4)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_le_bytes)
        };

        if !data.starts_with(b"BM") || word(14)? != BMP_INFO {
            return None;
        }

        let start = word(10)? as usize;
        let width = usize::try_from(word(18)? as i32).ok()?;
        let signed_height = word(22)? as i32;
        let bits = u16::from_le_bytes(data.get(28..30)?.try_into().ok()?);
        let height = signed_height.unsigned_abs() as usize;

        if width == 0 || height == 0 {
            return None;
        }

        let mut canvas = Canvas::new(width, height).ok()?;
        let body = data.get(start..).unwrap_or_default();

        if bits == 4 {
            let palette: Vec<Color> = data
                .get(54..)
                .unwrap_or_default()
                .as_chunks::<4>()
                .0
                .iter()
                .take((word(46)? as usize).min(16))
                .map(|entry| [entry[2], entry[1], entry[0]])
                .collect();
            let stride = width.div_ceil(8) * 4;

            for (row, line) in canvas
                .pixels
                .chunks_exact_mut(width)
                .zip(body.chunks(stride))
            {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let pair = line.get(x / 2).copied().unwrap_or(0);
                    let entry = if x % 2 == 0 { pair >> 4 } else { pair & 15 };
                    *pixel = palette.get(usize::from(entry)).copied().unwrap_or_default();
                }
            }
        } else if bits != 24 {
            return None;
        } else {
            for (row, line) in canvas
                .pixels
                .chunks_exact_mut(width)
                .zip(body.chunks(bmp_stride(width)))
            {
                for (pixel, [blue, green, red]) in row.iter_mut().zip(line.as_chunks::<3>().0) {
                    *pixel = [*red, *green, *blue];
                }
            }
        }

        if signed_height > 0 {
            canvas.pixels = canvas
                .pixels
                .chunks_exact(width)
                .rev()
                .flatten()
                .copied()
                .collect();
        }

        Some(canvas)
    }

    pub fn to_png(&self, level: u32) -> Option<Vec<u8>> {
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level.min(9)));

        for row in self.pixels.chunks_exact(self.width.max(1)) {
            encoder.write_all(&[0]).ok()?;
            encoder.write_all(row.as_flattened()).ok()?;
        }

        let mut header = Vec::with_capacity(13);
        header.extend((self.width as u32).to_be_bytes());
        header.extend((self.height as u32).to_be_bytes());
        header.extend([8, 2, 0, 0, 0]);

        let mut out = PNG_SIGNATURE.to_vec();
        write_chunk(&mut out, *b"IHDR", &header);
        write_chunk(&mut out, *b"IDAT", &encoder.finish().ok()?);
        write_chunk(&mut out, *b"IEND", &[]);
        Some(out)
    }

    pub fn from_png(data: &[u8]) -> Option<Canvas> {
        let mut rest = data.strip_prefix(PNG_SIGNATURE)?;
        let header = read_chunk(&mut rest)
            .filter(|(kind, _)| *kind == b"IHDR")?
            .1;
        let (size, format) = header.split_at_checked(8)?;
        let width = u32::from_be_bytes(size[..4].try_into().ok()?) as usize;
        let height = u32::from_be_bytes(size[4..].try_into().ok()?) as usize;

        let channels = match format {
            [8, 2, 0, 0, 0] => 3,
            [8, 3, 0, 0, 0] => 1,
            _ => return None,
        };

        if width == 0 || height == 0 || width.checked_mul(height)? > MAX_PIXELS {
            return None;
        }

        let mut palette: &[u8] = &[];
        let mut compressed = Vec::new();

        loop {
            match read_chunk(&mut rest)? {
                (b"PLTE", colors) => palette = colors,
                (b"IDAT", part) => compressed.extend_from_slice(part),
                (b"IEND", _) => break,
                (b"IHDR", _) => return None,
                _ => {}
            }
        }

        let line = width * channels;
        let size = (line + 1) * height;

        if size > compressed.len().saturating_mul(LARGEST_RATIO) {
            return None;
        }

        let mut lines = vec![0; size];
        flate2::read::ZlibDecoder::new(&compressed[..])
            .read_exact(&mut lines)
            .ok()?;
        unfilter(&mut lines, line, channels)?;
        let mut canvas = Canvas::new(width, height).ok()?;

        for (row, bytes) in canvas
            .pixels
            .chunks_exact_mut(width)
            .zip(lines.chunks_exact(line + 1))
        {
            for (pixel, sample) in row.iter_mut().zip(bytes[1..].chunks_exact(channels)) {
                *pixel = match sample {
                    [entry] => palette
                        .as_chunks::<3>()
                        .0
                        .get(usize::from(*entry))
                        .copied()?,
                    sample => sample.try_into().ok()?,
                };
            }
        }

        Some(canvas)
    }

    /// Draws two rows per line of text with half blocks, in the terminal's own colours when `ink` is given.
    pub fn to_text(&mut self, ink: Option<Color>) -> String {
        if self.height % 2 == 1 {
            self.height += 1;
            self.pixels.resize(self.width * self.height, [0; 3]);
        }

        let Some(first) = self.pixels.first().copied() else {
            return String::new();
        };

        let mut back = ink.map_or(first, |ink| ink.map(|part| !part));
        let mut front = ink.unwrap_or(first);
        let (mut back_set, mut front_set) = (false, false);
        let mut out = String::new();

        for rows in self.pixels.chunks_exact(self.width * 2) {
            let (upper, lower) = rows.split_at(self.width);

            for (upper, lower) in upper.iter().zip(lower) {
                let mut top = false;
                let mut bottom = false;

                if *upper != back {
                    top = true;

                    if *upper != front {
                        front = ink.unwrap_or(*upper);
                        front_set = false;
                    }
                }

                if *lower != back {
                    if *lower == front {
                        bottom = true;
                    } else if front_set {
                        bottom = true;
                        front = ink.unwrap_or(*lower);
                        front_set = false;
                    } else {
                        back = *lower;
                        back_set = false;
                    }
                }

                if ink.is_none() {
                    if !core::mem::replace(&mut back_set, true) {
                        set_terminal_color(&mut out, 48, back);
                    }

                    if !core::mem::replace(&mut front_set, true) {
                        set_terminal_color(&mut out, 38, front);
                    }
                }

                out.push(match (top, bottom) {
                    (true, true) => '\u{2588}',
                    (true, false) => '\u{2580}',
                    (false, true) => '\u{2584}',
                    (false, false) => ' ',
                });
            }

            if ink.is_none() {
                (back_set, front_set) = (false, false);
                out.push_str("\x1b[m");
            }

            out.push('\n');
        }

        out
    }
}

fn set_terminal_color(out: &mut String, target: u8, [red, green, blue]: Color) {
    out.push_str(&format!("\x1b[{target};2;{red};{green};{blue}m"));
}

fn checksum(kind: &[u8], data: &[u8]) -> u32 {
    let mut checksum = flate2::Crc::new();
    checksum.update(kind);
    checksum.update(data);
    checksum.sum()
}

fn write_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend_from_slice(data);
    out.extend(checksum(&kind, data).to_be_bytes());
}

fn read_chunk<'a>(rest: &mut &'a [u8]) -> Option<(&'a [u8; 4], &'a [u8])> {
    let (length, after) = rest.split_first_chunk::<4>()?;
    let (kind, after) = after.split_first_chunk::<4>()?;
    let (data, after) = after.split_at_checked(u32::from_be_bytes(*length) as usize)?;
    let (sum, after) = after.split_first_chunk::<4>()?;
    *rest = after;
    (checksum(kind, data) == u32::from_be_bytes(*sum)).then_some((kind, data))
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let estimate = i16::from(left) + i16::from(up) - i16::from(corner);
    let distance = |value: u8| (estimate - i16::from(value)).abs();

    if distance(left) <= distance(up) && distance(left) <= distance(corner) {
        left
    } else if distance(up) <= distance(corner) {
        up
    } else {
        corner
    }
}

fn unfilter(lines: &mut [u8], line: usize, channels: usize) -> Option<()> {
    let mut previous = vec![0; line];

    for row in lines.chunks_exact_mut(line + 1) {
        let (filter, row) = row.split_first_mut()?;

        for at in 0..line {
            let left = at.checked_sub(channels).map_or(0, |at| row[at]);
            let corner = at.checked_sub(channels).map_or(0, |at| previous[at]);
            let up = previous[at];

            let predicted = match *filter {
                FILTER_NONE => 0,
                FILTER_SUB => left,
                FILTER_UP => up,
                FILTER_AVERAGE => u16::midpoint(u16::from(left), u16::from(up)) as u8,
                FILTER_PAETH => paeth(left, up, corner),
                _ => return None,
            };

            row[at] = row[at].wrapping_add(predicted);
        }

        previous.copy_from_slice(row);
    }

    Some(())
}

fn dimension(lua: &Lua, index: c_int) -> Result<usize, String> {
    usize::try_from(lua.check_integer(index)?).map_err(|_| TOO_LARGE.to_owned())
}

/// Pays `steps` for every eight pixels, and makes sure so many pixels fit in memory.
fn pay(lua: &mut Lua, pixels: usize, steps: usize) -> Result<(), String> {
    lua.reserve(pixels.saturating_mul(size_of::<Color>()))?;
    lua.charge((pixels / super::BYTES_PER_STEP).saturating_mul(steps))
}

fn pixels_at(lua: &Lua, index: c_int) -> Result<usize, String> {
    Ok(CANVAS.at(lua, index)?.borrow().pixels.len())
}

fn push(lua: &mut Lua, canvas: Canvas) -> Outcome {
    let bytes = canvas.bytes();
    CANVAS.push(lua, canvas, bytes)?;
    Ok(1)
}

/// The pixels an image says it has, from the two sizes in its header. An image without any, or with
/// more than a canvas may hold, is refused later.
fn announced(header: Option<&[u8]>, read: fn([u8; 4]) -> u32) -> usize {
    let (sizes, _) = header.unwrap_or_default().as_chunks::<4>();

    sizes
        .iter()
        .map(|size| (read(*size) as i32).unsigned_abs() as usize)
        .fold(1, usize::saturating_mul)
        .min(MAX_PIXELS)
}

fn new(lua: &mut Lua) -> Outcome {
    let (width, height) = (dimension(lua, 1)?, dimension(lua, 2)?);
    let pixels = width.saturating_mul(height).min(MAX_PIXELS);
    pay(lua, pixels, 0)?;
    lua.charge(pixels / BLANK_PIXELS_PER_STEP)?;
    let canvas = Canvas::new(width, height)?;
    push(lua, canvas)
}

fn from_bmp(lua: &mut Lua) -> Outcome {
    let pixels = announced(lua.check_bytes(1)?.get(18..26), u32::from_le_bytes);
    pay(lua, pixels, READ_STEPS)?;
    let canvas = Canvas::from_bmp(lua.check_bytes(1)?).unwrap_or_default();
    push(lua, canvas)
}

fn from_png(lua: &mut Lua) -> Outcome {
    let pixels = announced(lua.check_bytes(1)?.get(16..24), u32::from_be_bytes);
    pay(lua, pixels, READ_STEPS)?;
    let canvas = Canvas::from_png(lua.check_bytes(1)?).unwrap_or_default();
    push(lua, canvas)
}

fn qr_option(lua: &mut Lua, field: &str) -> Result<Option<i64>, String> {
    lua.get_field(2, field);

    let value = if lua.is_none_or_nil(-1) {
        None
    } else {
        Some(lua.check_integer(-1)?)
    };

    lua.pop(1);
    Ok(value)
}

fn qr_level(lua: &mut Lua) -> Result<qrcode::EcLevel, String> {
    lua.get_field(2, "ecl");

    let level = if lua.is_none_or_nil(-1) {
        qrcode::EcLevel::L
    } else {
        match lua.check_bytes(-1)? {
            b"low" => qrcode::EcLevel::L,
            b"medium" => qrcode::EcLevel::M,
            b"quartile" => qrcode::EcLevel::Q,
            b"high" => qrcode::EcLevel::H,
            other => {
                return Err(format!(
                    "invalid option '{}'",
                    String::from_utf8_lossy(other)
                ));
            }
        }
    };

    lua.pop(1);
    Ok(level)
}

fn qr_code(lua: &mut Lua) -> Outcome {
    let data = lua.check_bytes(1)?.to_vec();
    lua.charge(QR_STEPS + data.len().saturating_mul(QR_STEPS_PER_BYTE))?;
    let (mut level, mut border) = (qrcode::EcLevel::L, 0);
    let (mut front, mut back) = ([0; 3], [255; 3]);

    if lua.top() >= 2 {
        lua.check_type(2, lua::Type::Table)?;
        level = qr_level(lua)?;
        border = qr_option(lua, "border")?
            .map_or(Ok(0), usize::try_from)
            .map_err(|_| TOO_LARGE.to_owned())?;
        front = qr_option(lua, "fg")?.map_or(front, color);
        back = qr_option(lua, "bg")?.map_or(back, color);
    }

    let code = qrcode::QrCode::with_error_correction_level(&data, level)
        .map_err(|_| "failed to encode qrcode".to_owned())?;
    let width = code.width();
    let full = width.saturating_add(border.saturating_mul(2));
    pay(lua, full.saturating_mul(full).min(MAX_PIXELS), 1)?;
    let mut canvas = Canvas::new(full, full)?;
    canvas.pixels.fill(back);

    for (position, module) in code.to_colors().into_iter().enumerate() {
        if module == qrcode::Color::Dark {
            let (x, y) = (position % width + border, position / width + border);
            canvas.pixels[x + y * full] = front;
        }
    }

    push(lua, canvas)
}

fn get(lua: &mut Lua) -> Outcome {
    let canvas = CANVAS.at(lua, 1)?;
    let canvas = canvas.borrow();
    let at = canvas.index(lua.check_integer(2)?, lua.check_integer(3)?)?;
    let [red, green, blue] = canvas.pixels[at];
    lua.push_integer(i64::from(u32::from_be_bytes([0, red, green, blue])));
    Ok(1)
}

fn return_canvas(lua: &mut Lua) -> Outcome {
    lua.set_top(1);
    Ok(1)
}

fn set(lua: &mut Lua) -> Outcome {
    let (x, y) = (lua.check_integer(2)?, lua.check_integer(3)?);
    let value = color(lua.check_integer(4)?);
    let canvas = CANVAS.at(lua, 1)?;
    let mut canvas = canvas.borrow_mut();
    let at = canvas.index(x, y)?;
    canvas.pixels[at] = value;
    return_canvas(lua)
}

fn fill(lua: &mut Lua) -> Outcome {
    let value = color(lua.check_integer(2)?);
    let pixels = pixels_at(lua, 1)?;
    lua.charge(pixels / super::BYTES_PER_STEP)?;
    CANVAS.at(lua, 1)?.borrow_mut().pixels.fill(value);
    return_canvas(lua)
}

fn size(lua: &mut Lua) -> Outcome {
    let canvas = CANVAS.at(lua, 1)?;
    let canvas = canvas.borrow();
    let (width, height) = (canvas.width as i64, canvas.height as i64);
    lua.push_integer(width);
    lua.push_integer(height);
    Ok(2)
}

fn multiply_size(lua: &mut Lua) -> Outcome {
    let factor = dimension(lua, 2)?;

    if factor < 2 {
        return Err("multiplier must be at least 2".to_owned());
    }

    let pixels = pixels_at(lua, 1)?.saturating_mul(factor.saturating_mul(factor));
    pay(lua, pixels.min(MAX_PIXELS), SCALE_STEPS)?;
    let canvas = CANVAS.at(lua, 1)?;
    let mut canvas = canvas.borrow_mut();
    *canvas = canvas.scaled(factor)?;
    CANVAS.resized(lua, 1, canvas.bytes());
    return_canvas(lua)
}

fn to_bmp(lua: &mut Lua) -> Outcome {
    let pixels = pixels_at(lua, 1)?;
    pay(lua, pixels, 1)?;
    let bytes = CANVAS.at(lua, 1)?.borrow().to_bmp();
    super::give(lua, &bytes)
}

fn to_png(lua: &mut Lua) -> Outcome {
    let level = if lua.is_none_or_nil(2) {
        DEFAULT_COMPRESSION
    } else {
        lua.check_integer(2)?
    };

    let pixels = pixels_at(lua, 1)?;
    pay(lua, pixels, WRITE_PNG_STEPS)?;
    let bytes = CANVAS
        .at(lua, 1)?
        .borrow()
        .to_png((level & 0xff) as u32)
        .ok_or_else(|| "failed to encode png".to_owned())?;
    super::give(lua, &bytes)
}

fn give_text(lua: &mut Lua, ink: Option<Color>) -> Outcome {
    let pixels = pixels_at(lua, 1)?;

    let longest = if ink.is_some() {
        PLAIN_TEXT_BYTES
    } else {
        COLOR_TEXT_BYTES
    };

    lua.charge(pixels.saturating_mul(TEXT_STEPS))?;
    lua.reserve(pixels.saturating_mul(longest))?;
    let canvas = CANVAS.at(lua, 1)?;
    let mut canvas = canvas.borrow_mut();
    let text = canvas.to_text(ink);
    CANVAS.resized(lua, 1, canvas.bytes());
    super::give(lua, text.as_bytes())
}

fn text(lua: &mut Lua) -> Outcome {
    give_text(lua, None)
}

fn black_and_white_text(lua: &mut Lua) -> Outcome {
    let ink = color(lua.check_integer(2)?);
    give_text(lua, Some(ink))
}

/// Opens Pluto's `canvas` library for drawing, reading and encoding small images.
pub fn open_canvas(lua: &mut Lua) -> Outcome {
    CANVAS.open(
        lua,
        &[
            ("new", new),
            ("bmp", from_bmp),
            ("png", from_png),
            ("qrcode", qr_code),
            ("get", get),
            ("set", set),
            ("fill", fill),
            ("size", size),
            ("mulsize", multiply_size),
            ("tobmp", to_bmp),
            ("topng", to_png),
            ("tostring", text),
            ("tobwstring", black_and_white_text),
        ],
        &[],
    )
}
