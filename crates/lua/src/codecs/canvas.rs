use core::ffi::c_int;
use std::io::{Read, Write};

use super::resource::{Resource, argument_bytes, argument_integer, host_functions, push_bytes};
use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::host::api::Outcome;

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
const CANVAS: Resource<Canvas> = Resource::new(c"astral:canvas", "canvas");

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

impl Canvas {
    pub fn new(width: usize, height: usize) -> Result<Canvas, String> {
        let count = width
            .checked_mul(height)
            .filter(|count| *count <= MAX_PIXELS)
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
        let size = (self.pixels.len() * 3) as u32;
        let mut out = b"BM".to_vec();

        for value in [BMP_INFO + size, 0, BMP_HEADER, BMP_INFO] {
            out.extend(value.to_le_bytes());
        }

        out.extend((self.width as i32).to_le_bytes());
        out.extend((-(self.height as i32)).to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(24u16.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend([0; 16]);
        out.extend(self.pixels.as_flattened());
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
                .chunks_exact_mut(width.max(1))
                .zip(body.chunks(stride.max(1)))
            {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let pair = line.get(x / 2).copied().unwrap_or(0);
                    let entry = if x % 2 == 0 { pair >> 4 } else { pair & 15 };
                    *pixel = palette.get(usize::from(entry)).copied().unwrap_or_default();
                }
            }
        } else {
            for (pixel, bytes) in canvas.pixels.iter_mut().zip(body.as_chunks::<3>().0) {
                *pixel = [bytes[2], bytes[1], bytes[0]];
            }
        }

        if signed_height >= 0 && width > 0 {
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
        let mut canvas = Canvas::new(width, height).ok()?;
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
        let mut lines = vec![0; (line + 1) * height];
        flate2::read::ZlibDecoder::new(&compressed[..])
            .read_exact(&mut lines)
            .ok()?;
        unfilter(&mut lines, line, channels)?;

        for (row, bytes) in canvas
            .pixels
            .chunks_exact_mut(width.max(1))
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
    usize::try_from(argument_integer(lua, index)?).map_err(|_| TOO_LARGE.to_owned())
}

fn new(lua: &mut Lua) -> Outcome {
    let canvas = Canvas::new(dimension(lua, 1)?, dimension(lua, 2)?)?;
    CANVAS.push(lua, canvas);
    Ok(1)
}

fn from_bmp(lua: &mut Lua) -> Outcome {
    let canvas = Canvas::from_bmp(argument_bytes(lua, 1)?).unwrap_or_default();
    CANVAS.push(lua, canvas);
    Ok(1)
}

fn from_png(lua: &mut Lua) -> Outcome {
    let canvas = Canvas::from_png(argument_bytes(lua, 1)?).unwrap_or_default();
    CANVAS.push(lua, canvas);
    Ok(1)
}

fn qr_option(lua: &mut Lua, field: &core::ffi::CStr) -> Result<Option<i64>, String> {
    lua.get_field_c(2, field);
    let value = if lua.is_none_or_nil(-1) {
        None
    } else {
        Some(argument_integer(lua, -1)?)
    };
    lua.pop(1);
    Ok(value)
}

fn qr_level(lua: &mut Lua) -> Result<qrcode::EcLevel, String> {
    lua.get_field_c(2, c"ecl");
    let level = if lua.is_none_or_nil(-1) {
        qrcode::EcLevel::L
    } else {
        match argument_bytes(lua, -1)? {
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
    let data = argument_bytes(lua, 1)?.to_vec();
    let (mut level, mut border) = (qrcode::EcLevel::L, 0);
    let (mut front, mut back) = ([0; 3], [255; 3]);

    if unsafe { lua::lua_gettop(lua.as_ptr()) } >= 2 {
        unsafe { crate::host::api::check_type(lua.as_ptr(), 2, lua::TTABLE) }?;
        level = qr_level(lua)?;
        border = qr_option(lua, c"border")?
            .map_or(Ok(0), usize::try_from)
            .map_err(|_| TOO_LARGE.to_owned())?;
        front = qr_option(lua, c"fg")?.map_or(front, color);
        back = qr_option(lua, c"bg")?.map_or(back, color);
    }

    let code = qrcode::QrCode::with_error_correction_level(&data, level)
        .map_err(|_| "failed to encode qrcode".to_owned())?;
    let width = code.width();
    let full = width.saturating_add(border.saturating_mul(2));
    let mut canvas = Canvas::new(full, full)?;
    canvas.pixels.fill(back);

    for (position, module) in code.to_colors().into_iter().enumerate() {
        if module == qrcode::Color::Dark {
            let (x, y) = (position % width + border, position / width + border);
            canvas.pixels[x + y * full] = front;
        }
    }

    CANVAS.push(lua, canvas);
    Ok(1)
}

fn get(lua: &mut Lua) -> Outcome {
    let canvas = CANVAS.view(lua, 1)?;
    let at = canvas.index(argument_integer(lua, 2)?, argument_integer(lua, 3)?)?;
    let [red, green, blue] = canvas.pixels[at];
    lua.push_integer(i64::from(u32::from_be_bytes([0, red, green, blue])));
    Ok(1)
}

fn return_canvas(lua: &mut Lua) -> Outcome {
    unsafe { lua::lua_settop(lua.as_ptr(), 1) };
    Ok(1)
}

fn set(lua: &mut Lua) -> Outcome {
    let (x, y) = (argument_integer(lua, 2)?, argument_integer(lua, 3)?);
    let value = color(argument_integer(lua, 4)?);
    let canvas = CANVAS.at(lua, 1)?;
    let at = canvas.index(x, y)?;
    canvas.pixels[at] = value;
    return_canvas(lua)
}

fn fill(lua: &mut Lua) -> Outcome {
    let value = color(argument_integer(lua, 2)?);
    CANVAS.at(lua, 1)?.pixels.fill(value);
    return_canvas(lua)
}

fn size(lua: &mut Lua) -> Outcome {
    let canvas = CANVAS.view(lua, 1)?;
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

    let canvas = CANVAS.at(lua, 1)?;
    *canvas = canvas.scaled(factor)?;
    return_canvas(lua)
}

fn to_bmp(lua: &mut Lua) -> Outcome {
    let bytes = CANVAS.view(lua, 1)?.to_bmp();
    push_bytes(lua, &bytes)
}

fn to_png(lua: &mut Lua) -> Outcome {
    let level = if lua.is_none_or_nil(2) {
        DEFAULT_COMPRESSION
    } else {
        argument_integer(lua, 2)?
    };
    let bytes = CANVAS
        .view(lua, 1)?
        .to_png((level & 0xff) as u32)
        .ok_or_else(|| "failed to encode png".to_owned())?;
    push_bytes(lua, &bytes)
}

fn text(lua: &mut Lua) -> Outcome {
    let text = CANVAS.at(lua, 1)?.to_text(None);
    push_bytes(lua, text.as_bytes())
}

fn black_and_white_text(lua: &mut Lua) -> Outcome {
    let ink = color(argument_integer(lua, 2)?);
    let text = CANVAS.at(lua, 1)?.to_text(Some(ink));
    push_bytes(lua, text.as_bytes())
}

host_functions! {
    canvas_new => new;
    canvas_bmp => from_bmp;
    canvas_png => from_png;
    canvas_qrcode => qr_code;
    canvas_get => get;
    canvas_set => set;
    canvas_fill => fill;
    canvas_size => size;
    canvas_mulsize => multiply_size;
    canvas_tobmp => to_bmp;
    canvas_topng => to_png;
    canvas_tostring => text;
    canvas_tobwstring => black_and_white_text;
}

/// Opens Pluto's `canvas` library for drawing, reading and encoding small images.
pub unsafe extern "C" fn open_canvas(state: *mut LuaState) -> c_int {
    CANVAS.open(
        &mut unsafe { Lua::from_raw(state) },
        &[
            (c"new", canvas_new),
            (c"bmp", canvas_bmp),
            (c"png", canvas_png),
            (c"qrcode", canvas_qrcode),
            (c"get", canvas_get),
            (c"set", canvas_set),
            (c"fill", canvas_fill),
            (c"size", canvas_size),
            (c"mulsize", canvas_mulsize),
            (c"tobmp", canvas_tobmp),
            (c"topng", canvas_topng),
            (c"tostring", canvas_tostring),
            (c"tobwstring", canvas_tobwstring),
        ],
        &[],
    )
}
