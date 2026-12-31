use crate::color::Color;
use crate::mask::{Bounds, Mask};
use crate::recipe::{Fill, POINTS, Recipe, Shadow};

const CHANNELS: usize = 4;

/// Pixels this clear say nothing about the colour of a picture.
const VISIBLE: u8 = 32;

/// Colours that differ by less are the same one after a picture was made smaller.
const SAME_COLOR: i16 = 24;

/// A square needs less ink than this to be drawn, so thin lines stay whole.
const SQUARE_INK: f32 = 0.38;

/// Pixels with red, green, blue and alpha, not multiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Icons that are drawn in white or grey take whatever colour the screen gives them. A colour of
/// their own says something, such as a green connection.
fn takes_any_color(picture: &Picture) -> bool {
    let mut lowest = [i16::MAX; 3];
    let mut highest = [i16::MIN; 3];

    for pixel in picture.pixels.as_chunks::<CHANNELS>().0 {
        if pixel[3] >= VISIBLE {
            for channel in 0..3 {
                lowest[channel] = lowest[channel].min(i16::from(pixel[channel]));
                highest[channel] = highest[channel].max(i16::from(pixel[channel]));
            }
        }
    }

    let lightest = highest.into_iter().max().unwrap_or(i16::MIN);
    let darkest = lowest.into_iter().min().unwrap_or(i16::MAX);

    lightest != i16::MIN && lightest - darkest <= SAME_COLOR
}

fn mask_of(picture: &Picture) -> Mask {
    Mask {
        width: picture.width,
        height: picture.height,
        ink: picture
            .pixels
            .as_chunks::<CHANNELS>()
            .0
            .iter()
            .map(|pixel| f32::from(pixel[3]) / 255.0)
            .collect(),
    }
}

/// How far each effect reaches past the shape on the left, top, right and bottom.
fn room(recipe: &Recipe, unit: f32) -> [f32; 4] {
    let thicker = recipe.thicker.unwrap_or_default();

    let [left, top, right, bottom] = recipe.shadow.as_ref().map_or([0.0; 4], |shadow| {
        [-shadow.x, -shadow.y, shadow.x, shadow.y].map(|reach| (reach + shadow.blur).max(0.0))
    });

    [left, top, right, bottom].map(|reach| (reach + thicker) * unit)
}

struct Gradient {
    from: [f32; 4],
    to: [f32; 4],
    direction: (f32, f32),
    start: f32,
    length: f32,
}

impl Gradient {
    fn over(fill: &Fill, [left, top, right, bottom]: Bounds) -> Option<Self> {
        let (down, across) = fill.angle.to_radians().sin_cos();
        let along = |column: usize, row: usize| column as f32 * across + row as f32 * down;

        let corners = [
            along(left, top),
            along(right, top),
            along(left, bottom),
            along(right, bottom),
        ];

        let start = corners.into_iter().fold(f32::INFINITY, f32::min);
        let end = corners.into_iter().fold(f32::NEG_INFINITY, f32::max);

        Some(Self {
            from: Color::parse(&fill.from)?.channels(),
            to: Color::parse(fill.to.as_ref().unwrap_or(&fill.from))?.channels(),
            direction: (across, down),
            start,
            length: (end - start).max(1.0),
        })
    }

    fn at(&self, column: usize, row: usize) -> [f32; 4] {
        let along = column as f32 * self.direction.0 + row as f32 * self.direction.1;
        let share = ((along - self.start) / self.length).clamp(0.0, 1.0);

        std::array::from_fn(|channel| {
            self.from[channel] + (self.to[channel] - self.from[channel]) * share
        })
    }
}

/// Layers of paint, each already multiplied by its alpha.
struct Canvas {
    width: usize,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    fn paint(&mut self, mask: &Mask, color_at: impl Fn(usize, usize) -> [f32; 4]) {
        for (index, (under, ink)) in self.pixels.iter_mut().zip(&mask.ink).enumerate() {
            if *ink <= 0.0 {
                continue;
            }

            let [red, green, blue, alpha] = color_at(index % self.width, index / self.width);
            let alpha = alpha * ink;
            let over = [red * alpha, green * alpha, blue * alpha, alpha];
            *under = std::array::from_fn(|channel| over[channel] + under[channel] * (1.0 - alpha));
        }
    }

    fn into_pixels(self) -> Vec<u8> {
        self.pixels
            .into_iter()
            .flat_map(|[red, green, blue, alpha]| {
                let whole = if alpha > 0.0 { alpha } else { 1.0 };
                [red / whole, green / whole, blue / whole, alpha]
            })
            .map(|channel| (channel * 255.0).round().clamp(0.0, 255.0) as u8)
            .collect()
    }
}

fn shaded(shape: &Mask, shadow: &Shadow, unit: f32) -> Mask {
    shape
        .moved(shadow.x * unit, shadow.y * unit)
        .blurred(shadow.blur * unit)
}

fn plain(color: Color) -> impl Fn(usize, usize) -> [f32; 4] {
    let channels = color.channels();

    move |_, _| channels
}

/// Draws a picture again by the recipe. Pictures with colours of their own, and empty ones, give
/// nothing.
pub fn restyled(picture: &Picture, recipe: &Recipe) -> Option<Picture> {
    let is_whole = picture.pixels.len() == picture.width * picture.height * CHANNELS;

    if !is_whole || !takes_any_color(picture) || recipe.check().is_err() {
        return None;
    }

    let unit = picture.width as f32 / POINTS;
    let mut shape = mask_of(picture).with_room(room(recipe, unit));

    if let Some(thicker) = recipe.thicker.filter(|thicker| *thicker > 0.0) {
        shape = shape.thicker(thicker * unit);
    }

    if let Some(pixels) = recipe.pixels {
        shape = shape.squares((pixels as usize).min(picture.width), SQUARE_INK);
    }

    let bounds = shape.bounds()?;

    let mut canvas = Canvas {
        width: picture.width,
        pixels: vec![[0.0; 4]; picture.width * picture.height],
    };

    if let Some(shadow) = &recipe.shadow {
        canvas.paint(
            &shaded(&shape, shadow, unit),
            plain(Color::parse(&shadow.color)?),
        );
    }

    if let Some(inside) = &recipe.inside {
        canvas.paint(&shape.enclosed(), plain(Color::parse(&inside.color)?));
    }

    let gradient = Gradient::over(&recipe.fill, bounds)?;
    canvas.paint(&shape, |column, row| gradient.at(column, row));

    Some(Picture {
        width: picture.width,
        height: picture.height,
        pixels: canvas.into_pixels(),
    })
}
