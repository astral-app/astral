use astral_graphics::{picture_file, svg};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

const WIDTH: f64 = 1200.0;
const HEIGHT: f64 = 630.0;
const MARGIN: f64 = 30.0;
const GAP: f64 = 24.0;
const SCREEN_RATIO: f64 = 852.0 / 393.0;
const MOST_SCREENS: usize = 4;
const CORNER: f64 = 26.0;
const CLOSE_UP: f64 = 620.0;
const BELOW_STATUS: f64 = 0.19;

struct Pane<'a> {
    picture: &'a [u8],
    width: f64,
    from: f64,
}

fn drawn(pane: &Pane, place: usize, left: f64) -> String {
    let height = HEIGHT - 2.0 * MARGIN;
    let picture = STANDARD.encode(pane.picture);
    let whole = pane.width * SCREEN_RATIO;
    let top = MARGIN - pane.from * whole;
    let width = pane.width;

    format!(
        "<clipPath id='p{place}'><rect x='{left}' y='{MARGIN}' width='{width}' height='{height}' rx='{CORNER}'/></clipPath>\
         <image clip-path='url(#p{place})' x='{left}' y='{top}' width='{width}' height='{whole}' preserveAspectRatio='none' href='data:image/png;base64,{picture}'/>\
         <rect x='{left}' y='{MARGIN}' width='{width}' height='{height}' rx='{CORNER}' fill='none' stroke='#ffffff' stroke-opacity='.16' stroke-width='2'/>"
    )
}

fn compared<'a>(before: &'a [u8], after: &'a [u8]) -> Option<Vec<Pane<'a>>> {
    let (first, last) = picture_file::changed_rows(before, after)?;
    let rows = picture_file::size(after)?[1];
    let width = (WIDTH - 2.0 * MARGIN - GAP) / 2.0;
    let shown = (HEIGHT - 2.0 * MARGIN) / (width * SCREEN_RATIO);
    let middle = f64::midpoint(f64::from(first), f64::from(last)) / f64::from(rows);
    let start = f64::from(first) / f64::from(rows);
    let fits = f64::from(last - first) / f64::from(rows) <= shown;
    let from = if fits { middle - shown / 2.0 } else { start };

    Some(
        [before, after]
            .map(|picture| Pane {
                picture,
                width,
                from: from.clamp(0.0, 1.0 - shown),
            })
            .into(),
    )
}

fn whole(pictures: &[Vec<u8>]) -> Vec<Pane<'_>> {
    pictures
        .iter()
        .take(MOST_SCREENS)
        .map(|picture| Pane {
            picture,
            width: (HEIGHT - 2.0 * MARGIN) / SCREEN_RATIO,
            from: 0.0,
        })
        .collect()
}

fn background(picture: &[u8]) -> String {
    let [red, green, blue] = picture_file::average(picture)
        .unwrap_or([26, 19, 33])
        .map(|part| u16::from(part) * 3 / 5 + 16);

    format!("rgb({red},{green},{blue})")
}

pub fn plain() -> std::io::Result<Vec<u8>> {
    let sign = STANDARD.encode(include_bytes!("../../../packages/assets/logo.svg"));
    let card = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {WIDTH} {HEIGHT}'><rect width='{WIDTH}' height='{HEIGHT}' fill='#1A1321'/><image href='data:image/svg+xml;base64,{sign}' x='480' y='195' width='240' height='240'/></svg>"
    );

    svg::png(card.as_bytes(), WIDTH as u32, HEIGHT as u32)
        .ok_or_else(|| std::io::Error::other("Failed to draw the plain card"))
}

pub fn draw(pictures: &[Vec<u8>], is_comparison: bool) -> Result<Vec<u8>, String> {
    let panes = match pictures {
        [before, after] if is_comparison => compared(before, after),
        _ => None,
    }
    .unwrap_or_else(|| match pictures {
        [only] => vec![Pane {
            picture: only,
            width: CLOSE_UP,
            from: BELOW_STATUS,
        }],
        several => whole(several),
    });

    let taken = panes.iter().map(|pane| pane.width).sum::<f64>()
        + GAP * panes.len().saturating_sub(1) as f64;
    let mut left = (WIDTH - taken) / 2.0;
    let mut screens = String::new();

    for (place, pane) in panes.iter().enumerate() {
        screens.push_str(&drawn(pane, place, left));
        left += pane.width + GAP;
    }

    let behind = pictures
        .last()
        .map_or_else(String::new, |picture| background(picture));
    let card = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {WIDTH} {HEIGHT}'><rect width='{WIDTH}' height='{HEIGHT}' fill='{behind}'/>{screens}</svg>"
    );

    svg::png(card.as_bytes(), WIDTH as u32, HEIGHT as u32)
        .ok_or_else(|| "Failed to draw the card".to_owned())
}
