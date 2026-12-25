use serde_json::Value;

use super::host::{self, Request};
use super::{own_themes, theme, theme_prompt};
use crate::support::translations::tr;

pub const WIDTH: f64 = 360.0;
pub const HEIGHT: f64 = 640.0;
const FOUND: i32 = 200;
const FILE_NAME: &str = "astral-theme.png";
const MAX_PICTURE: usize = 16 << 20;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const CHUNK_OVERHEAD: usize = 12;
const TEXT_CHUNK: &[u8; 4] = b"tEXt";
const KEYWORD: &[u8] = b"astral-theme\0";
const RESIZED: [&str; 5] = ["format=", "quality=", "width=", "height=", "animated="];

/// The PNG chunks after the signature, as their place, kind and contents.
fn chunks(png: &[u8]) -> impl Iterator<Item = (usize, &[u8], &[u8])> {
    let mut at = SIGNATURE.len();

    std::iter::from_fn(move || {
        let length = png.get(at..at + 4)?.try_into().ok()?;
        let length = usize::try_from(u32::from_be_bytes(length)).ok()?;
        let kind = png.get(at + 4..at + 8)?;
        let contents = png.get(at + 8..(at + 8).checked_add(length)?)?;
        let place = at;
        at = place + CHUNK_OVERHEAD + length;

        Some((place, kind, contents))
    })
}

fn with_link(mut png: Vec<u8>, link: &str) -> Option<Vec<u8>> {
    let (end, ..) = chunks(&png).find(|(_, kind, _)| *kind == b"IEND")?;
    let contents = [KEYWORD, link.as_bytes()].concat();
    let named = [TEXT_CHUNK.as_slice(), &contents].concat();
    let mut sum = flate2::Crc::new();
    sum.update(&named);
    let chunk = [
        u32::try_from(contents.len()).ok()?.to_be_bytes().as_slice(),
        &named,
        &sum.sum().to_be_bytes(),
    ]
    .concat();
    png.splice(end..end, chunk);

    Some(png)
}

fn written_link(picture: &[u8]) -> Option<String> {
    if !picture.starts_with(SIGNATURE) {
        return None;
    }

    chunks(picture)
        .filter(|(_, kind, _)| *kind == TEXT_CHUNK)
        .find_map(|(_, _, contents)| contents.strip_prefix(KEYWORD))
        .and_then(|link| String::from_utf8(link.to_vec()).ok())
}

#[cfg(not(feature = "graphics"))]
fn drawn_link(_: &[u8]) -> Option<String> {
    None
}

/// Reads the QR code, for pictures an app saved again without the text inside.
#[cfg(feature = "graphics")]
fn drawn_link(picture: &[u8]) -> Option<String> {
    const LARGEST_SIDE: u32 = 2048;

    let pixels = crate::render::convert::to_rgba(picture, LARGEST_SIDE)?;
    let width = usize::try_from(pixels.width).ok()?;
    let height = usize::try_from(pixels.height).ok()?;
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        let at = (y * width + x) * 4;
        let sum: u16 = pixels.data[at..at + 3].iter().copied().map(u16::from).sum();

        u8::try_from(sum / 3).unwrap_or(u8::MAX)
    });

    prepared
        .detect_grids()
        .iter()
        .filter_map(|grid| grid.decode().ok())
        .map(|(_, text)| text)
        .find(|text| text.starts_with(own_themes::LINK_PREFIX))
}

/// The theme inside a picture astral made.
pub fn read(picture: &[u8]) -> Option<Value> {
    written_link(picture)
        .and_then(|link| own_themes::parse_full_link(&link))
        .or_else(|| own_themes::parse_full_link(&drawn_link(picture)?))
}

pub fn is_picture(data: &[u8]) -> bool {
    data.starts_with(SIGNATURE)
        || data.starts_with(b"\xff\xd8\xff")
        || (data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP"))
}

#[cfg(not(feature = "graphics"))]
pub fn picture(_: &Value) -> Option<Vec<u8>> {
    None
}

#[cfg(feature = "graphics")]
pub fn picture(theme: &Value) -> Option<Vec<u8>> {
    let link = own_themes::full_link(theme)?;
    let png = crate::render::image::render(&drawing::card(theme, &link))?;

    with_link(png, &link)
}

#[cfg(feature = "graphics")]
mod drawing {
    use serde_json::{Value, json};

    use super::{HEIGHT, WIDTH};
    use crate::app::own_themes;
    use crate::render::swatch::parse_color;
    use crate::wire::theme::shown_color;

    const SCALE: f64 = 3.0;
    const BACKGROUND: u32 = 0xFF1A_1A1E;
    const SURFACE: u32 = 0xFF24_2429;
    const TEXT: u32 = 0xFFFB_FBFB;
    const BODY: u32 = 0xFFDF_E0E2;
    const MUTED: u32 = 0xFF96_979E;
    const ACCENT: u32 = 0xFF58_65F2;
    const WHITE: u32 = 0xFFFF_FFFF;
    const BLACK: u32 = 0xFF00_0000;
    const MARGIN: f64 = 24.0;
    const STRIPES: u32 = 128;
    const CODE_SIDE: f64 = 312.0;
    const CODE_TOP: f64 = HEIGHT - MARGIN - CODE_SIDE;
    const QUIET: usize = 4;
    const LONGEST_CODE: usize = 1800;
    const SWATCHES: usize = 9;

    fn rect(x: f64, y: f64, width: f64, height: f64, radius: f64, color: u32) -> Value {
        json!({"type": "rect", "x": x, "y": y, "w": width, "h": height, "radius": radius, "color": color})
    }

    fn circle(x: f64, y: f64, radius: f64, color: u32) -> Value {
        json!({"type": "circle", "x": x, "y": y, "r": radius, "color": color})
    }

    /// The theme's own colour for one of Discord's, or what the theme in use makes of it.
    fn drawn_with(theme: &Value, color: u32) -> u32 {
        theme["colors"]
            .get(format!("{color:08X}"))
            .and_then(Value::as_str)
            .and_then(argb)
            .unwrap_or_else(|| shown_color(color))
    }

    fn argb(text: &str) -> Option<u32> {
        u32::from_str_radix(text, 16).ok()
    }

    fn stops(theme: &Value) -> Vec<u32> {
        let stops: Vec<u32> = theme["background"]["gradient"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(|text| parse_color(text.as_bytes()))
            .collect();

        if stops.is_empty() {
            vec![drawn_with(theme, BACKGROUND)]
        } else {
            stops
        }
    }

    fn mixed(from: u32, to: u32, share: f64) -> u32 {
        [0, 8, 16].into_iter().fold(0xFF00_0000, |color, shift| {
            let from = f64::from((from >> shift) & 0xFF);
            let to = f64::from((to >> shift) & 0xFF);
            let channel = (from + (to - from) * share).round() as u32;

            color | (channel << shift)
        })
    }

    fn between(stops: &[u32], share: f64) -> u32 {
        let place = share * (stops.len() - 1) as f64;
        let index = (place as usize).min(stops.len() - 1);
        let next = (index + 1).min(stops.len() - 1);

        mixed(stops[index], stops[next], place - index as f64)
    }

    fn backdrop(theme: &Value) -> Vec<Value> {
        let stops = stops(theme);
        let height = HEIGHT / f64::from(STRIPES);

        (0..STRIPES)
            .map(|stripe| {
                let share = f64::from(stripe) / f64::from(STRIPES - 1);
                let top = f64::from(stripe) * height;

                rect(0.0, top, WIDTH, height + 1.0, 0.0, between(&stops, share))
            })
            .collect()
    }

    fn message(theme: &Value, top: f64, avatar: u32, lines: &[f64]) -> Vec<Value> {
        let mut items = vec![
            circle(MARGIN + 34.0, top + 18.0, 18.0, avatar),
            rect(
                MARGIN + 62.0,
                top + 2.0,
                84.0,
                10.0,
                5.0,
                drawn_with(theme, TEXT),
            ),
            rect(
                MARGIN + 154.0,
                top + 3.0,
                36.0,
                8.0,
                4.0,
                drawn_with(theme, MUTED),
            ),
        ];
        items.extend(lines.iter().zip(0u8..).map(|(width, line)| {
            let below = f64::from(line).mul_add(16.0, top + 20.0);

            rect(
                MARGIN + 62.0,
                below,
                *width,
                9.0,
                4.5,
                drawn_with(theme, BODY),
            )
        }));

        items
    }

    fn swatches(theme: &Value) -> Vec<u32> {
        let mut colors = vec![drawn_with(theme, ACCENT)];
        let named = theme["colors"]
            .as_object()
            .into_iter()
            .flat_map(|colors| colors.values())
            .filter_map(Value::as_str)
            .filter_map(argb);

        for color in named {
            let color = color | 0xFF00_0000;

            if !colors.contains(&color) {
                colors.push(color);
            }
        }

        colors.truncate(SWATCHES);
        colors
    }

    /// The code's dark squares, with neighbours in a line drawn as one.
    fn code(link: &str) -> Option<Vec<Value>> {
        if link.len() > LONGEST_CODE {
            return None;
        }

        let code = qrcode::QrCode::with_error_correction_level(link, qrcode::EcLevel::L).ok()?;
        let side = code.width();
        let square = CODE_SIDE / (side + QUIET * 2) as f64;
        let place = |index: usize| (index + QUIET) as f64 * square;
        let mut items = vec![rect(MARGIN, CODE_TOP, CODE_SIDE, CODE_SIDE, 16.0, WHITE)];

        for (line, squares) in code.to_colors().chunks(side).enumerate() {
            let mut column = 0;

            for run in squares.chunk_by(|left, right| left == right) {
                if run[0] == qrcode::Color::Dark {
                    items.push(rect(
                        MARGIN + place(column),
                        CODE_TOP + place(line),
                        run.len() as f64 * square,
                        square,
                        0.0,
                        BLACK,
                    ));
                }

                column += run.len();
            }
        }

        Some(items)
    }

    pub fn card(theme: &Value, link: &str) -> Value {
        let accent = drawn_with(theme, ACCENT);
        let mut items = backdrop(theme);
        items.extend([
            json!({"type": "text", "x": MARGIN, "y": 26, "width": WIDTH - MARGIN * 2.0, "size": 28, "weight": "bold",
                "text": own_themes::text(theme, "name"), "color": drawn_with(theme, TEXT)}),
            json!({"type": "text", "x": MARGIN, "y": 62, "size": 14, "weight": "semibold", "text": "astral",
                "color": drawn_with(theme, MUTED)}),
            rect(MARGIN, 92.0, WIDTH - MARGIN * 2.0, 140.0, 16.0, drawn_with(theme, SURFACE)),
        ]);
        items.extend(message(theme, 108.0, accent, &[190.0, 120.0]));
        items.extend(message(theme, 172.0, drawn_with(theme, MUTED), &[150.0]));
        items.extend(
            swatches(theme)
                .into_iter()
                .zip(0u8..)
                .map(|(color, index)| {
                    circle(
                        f64::from(index).mul_add(36.0, MARGIN + 12.0),
                        258.0,
                        12.0,
                        color,
                    )
                }),
        );
        items.extend(code(link).unwrap_or_default());

        json!({"width": WIDTH, "height": HEIGHT, "scale": SCALE, "background": BACKGROUND, "items": items})
    }
}

pub fn send(theme: &Value) {
    if let Some(picture) = picture(theme) {
        host::request(Request::SaveFile {
            name: FILE_NAME,
            contents: &picture,
        });
    }
}

pub fn offer(picture: &[u8]) {
    match read(picture) {
        Some(theme) => theme_prompt::ask_to_add(theme),
        None => host::toast(tr("ASTRAL_THEME_PICTURE_EMPTY"), ""),
    }
}

/// The address of the picture as it was sent, not the smaller copy a chat shows.
fn original(url: &str) -> String {
    let url = url.replacen("://media.discordapp.net/", "://cdn.discordapp.com/", 1);
    let Some((address, query)) = url.split_once('?') else {
        return url;
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|part| {
            !part.trim_matches('=').is_empty() && !RESIZED.iter().any(|name| part.starts_with(name))
        })
        .collect();

    if kept.is_empty() {
        address.to_owned()
    } else {
        format!("{address}?{}", kept.join("&"))
    }
}

pub fn add_from(url: &str) {
    let url = original(url);

    crate::support::executor::spawn(move || {
        let (status, picture) = theme::fetch(&url);

        if status == FOUND && picture.len() <= MAX_PICTURE {
            offer(&picture);
        } else {
            host::toast(tr("ASTRAL_THEME_IMPORT_FAILED"), "");
        }
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn theme() -> Value {
        json!({
            "id": "custom",
            "name": "Night Sky",
            "colors": {"FF5865F2": "FF8B5CF6", "FFFBFBFB": "FFEDE9FE", "FF277ECD": "FF22D3EE"},
            "background": {"gradient": ["#3B2380", "#120B2E"]},
            "living": {"scene": "aurora"},
        })
    }

    fn expected() -> Value {
        let mut theme = theme();
        theme.as_object_mut().expect("fields").remove("id");
        theme
    }

    #[test]
    fn a_picture_carries_its_theme() {
        let picture = picture(&theme()).expect("draw");

        if let Ok(path) = std::env::var("ASTRAL_THEME_CARD") {
            std::fs::write(path, &picture).expect("write");
        }

        assert!(is_picture(&picture));
        assert_eq!(read(&picture), Some(expected()));
    }

    #[test]
    fn a_picture_saved_again_is_read_from_its_code() {
        let picture = picture(&theme()).expect("draw");
        let drawn = image::load_from_memory(&picture).expect("decode");
        let mut again = std::io::Cursor::new(Vec::new());
        drawn
            .resize(720, 1280, image::imageops::FilterType::Triangle)
            .write_to(&mut again, image::ImageFormat::Png)
            .expect("save");
        let again = again.into_inner();

        assert_eq!(written_link(&again), None);
        assert_eq!(read(&again), Some(expected()));
    }

    #[test]
    fn a_theme_too_long_for_a_code_is_still_inside() {
        let mut long = theme();
        let noise: String = (0..12_000u32)
            .map(|index| char::from(b'a' + (index.wrapping_mul(2_654_435_761) >> 27) as u8 % 26))
            .collect();
        long["living"] = json!({"shader": noise});
        let read = read(&picture(&long).expect("draw")).expect("read");

        assert_eq!(read["living"], long["living"]);
    }

    #[test]
    fn other_pictures_hold_no_theme() {
        assert_eq!(read(SIGNATURE), None);
        assert_eq!(read(b"GIF89a"), None);
    }

    #[test]
    fn the_picture_is_fetched_as_it_was_sent() {
        assert_eq!(
            original(
                "https://media.discordapp.net/attachments/1/2/astral-theme.png?ex=1&is=2&hm=3&=&format=webp&width=300&height=500"
            ),
            "https://cdn.discordapp.com/attachments/1/2/astral-theme.png?ex=1&is=2&hm=3"
        );
        assert_eq!(
            original("https://a.test/x.png?width=3"),
            "https://a.test/x.png"
        );
    }
}
