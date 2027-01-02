use crate::shader::{self, Painting};

use super::{AstralPageSpec, Builder, SUBTLE_BORDER, list, style, text_or_empty};

const SAMPLE_BACKGROUND: u32 = 0xFF11_1214;
const MAX_PICTURES: usize = 60;
const GAP: f64 = 12.0;
const RADIUS: f64 = 12.0;
const TITLE_SIZE: f64 = 12.0;
const TITLE_GAP: f64 = 6.0;

#[derive(Hash)]
pub(super) struct Picture {
    key: Vec<u8>,
    source: Vec<u8>,
    title: Vec<u8>,
    color: u32,
    width: u32,
    height: u32,
}

pub(super) fn pictures_of(spec: &AstralPageSpec) -> Vec<Picture> {
    list(spec.pictures, spec.picture_count)
        .iter()
        .take(MAX_PICTURES)
        .map(|picture| Picture {
            key: text_or_empty(picture.key),
            source: text_or_empty(picture.source),
            title: text_or_empty(picture.title),
            color: picture.color,
            width: picture.width,
            height: picture.height,
        })
        .filter(|picture| picture.width > 0 && picture.height > 0)
        .collect()
}

fn sampled(picture: &Picture) -> Option<Painting> {
    (picture.source == shader::SAMPLE.as_bytes())
        .then(shader::sampled)
        .flatten()
}

impl Builder<'_> {
    fn picture(&mut self, picture: &Picture) -> i32 {
        let properties = self.properties;
        let (width, height) = (f64::from(picture.width), f64::from(picture.height));

        let shown = if let Some(painting) = sampled(picture) {
            let node = self.allocate();
            shader::create(&mut self.out, node, &painting);
            let frame = self.node(b"view", 5);
            self.long(properties.background, SAMPLE_BACKGROUND);
            self.out.prop_bool(properties.clip, true);
            self.children(frame, &[node]);
            frame
        } else if picture.source.is_empty() {
            let swatch = self.node(b"view", 6);
            self.long(properties.background, picture.color);
            self.long(properties.border_color, SUBTLE_BORDER);
            self.out.prop_number(properties.border_width, 1.0);
            swatch
        } else {
            let image = self.node(b"image", 5);
            self.out.prop_string(properties.uri, &picture.source);
            self.out.prop_string(properties.scale, b"fit");
            image
        };

        self.out.prop_number(properties.width, width);
        self.out.prop_number(properties.height, height);
        self.out.prop_number(properties.radius, RADIUS);

        if picture.title.is_empty() && picture.key.is_empty() {
            return shown;
        }

        let title = self.text(&picture.title, style(TITLE_SIZE, 500, 0.62, 1, false));
        let opens = !picture.key.is_empty();
        let column = self.node(b"view", if opens { 7 } else { 4 });

        if opens {
            self.out.prop_string(
                properties.accessibility_id,
                &[b"astral.row.".as_slice(), &picture.key].concat(),
            );
            self.events(properties.on, b"press");
            self.out.prop_string(properties.role, b"button");
        }

        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, TITLE_GAP);
        self.out.prop_number(properties.width, width);
        self.children(column, &[shown, title]);
        column
    }

    /// A row of pictures or colours that scrolls sideways.
    pub(super) fn picture_strip(&mut self, pictures: &[Picture]) -> i32 {
        let properties = self.properties;
        let shown: Vec<i32> = pictures
            .iter()
            .map(|picture| self.picture(picture))
            .collect();
        let row = self.node(b"view", 2);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_number(properties.gap, GAP);
        self.children(row, &shown);
        let strip = self.node(b"hscroll", 1);
        self.out.prop_string(properties.width, b"fill");
        self.children(strip, &[row]);
        strip
    }
}
