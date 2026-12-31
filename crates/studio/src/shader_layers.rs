//! Writes a shader addon's `paint` function from layers stacked like in a picture editor, and reads it back.

use std::fmt::Write;

use serde::{Deserialize, Serialize};

const MOST_LAYERS: usize = 6;
const OWN: &str = "own";
const OWN_PAINT: &str = "own_paint";
const PAINT: &str = "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {\n";
const BEGIN: &str = "    var picture = vec4f(0.0);\n";
const END: &str = "    return vec4f(picture.rgb / max(picture.a, 0.001), picture.a);\n}\n";
const TAKE_OWN: &str = "    let own = own_paint(at, size, time);\n";
const OWN_SHAPE: &str = "vec2f(own.a, 0.0), own.rgb, own.rgb";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    Over,
    Add,
    Screen,
    Multiply,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// One of [`kinds`], or "own" for code written by hand.
    pub kind: String,
    /// The kind's sliders, in their order.
    pub values: Vec<f64>,
    /// The numbers of its two colours, from 0.
    pub colors: [usize; 2],
    pub strength: f64,
    pub blend: Blend,
    /// The functions of a layer written by hand, whose `own_paint` draws it.
    #[serde(default)]
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Slider {
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub start: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Kind {
    pub kind: &'static str,
    pub label: &'static str,
    pub sliders: Vec<Slider>,
    pub blend: Blend,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choices {
    pub most: usize,
    pub kinds: Vec<Kind>,
}

struct Shape {
    kind: &'static str,
    label: &'static str,
    helper: &'static str,
    uses_chance: bool,
    blend: Blend,
    sliders: &'static [(&'static str, f64, f64, f64)],
}

const CHANCE: &str = "fn layer_chance(cell: vec2f) -> f32 {
    return fract(sin(dot(cell, vec2f(41.3, 289.1))) * 4375.85);
}
";

const SHAPES: [Shape; 7] = [
    Shape {
        kind: "waves",
        label: "Waves",
        helper: "fn layer_waves(at: vec2f, size: vec2f, time: f32, place: f32, width: f32, folds: f32) -> vec2f {
    let x = at.x + place;
    let sway = sin(x * 5.0 + time * 0.5) * 0.06 + sin(x * 11.0 - time * 0.3) * 0.03;
    let fold = 0.65 + 0.35 * sin(x * folds + sin(at.y * 4.0 + time) * 2.0);
    let light = (1.0 - smoothstep(0.0, width, abs(at.y - place - sway))) * fold;
    return vec2f(light, 1.0 - light);
}
",
        uses_chance: false,
        blend: Blend::Add,
        sliders: &[
            ("Speed", 0.0, 3.0, 1.0),
            ("Height", 0.0, 1.0, 0.4),
            ("Width", 0.05, 1.0, 0.34),
            ("Folds", 0.0, 60.0, 26.0),
        ],
    },
    Shape {
        kind: "ripples",
        label: "Ripples",
        helper: "fn layer_ripples(at: vec2f, size: vec2f, time: f32, count: f32, bend: f32, shine: f32) -> vec2f {
    var place = vec2f(at.x, at.y * size.y / size.x) * count;
    var light = 0.0;

    for (var turn = 1.0; turn <= 4.0; turn += 1.0) {
        place += vec2f(sin(place.y + time * 0.4 * turn), cos(place.x - time * 0.3 * turn)) * bend;
        light += 0.12 / (0.15 + abs(sin(place.x + place.y)));
    }

    return vec2f(light * shine, light * shine);
}
",
        uses_chance: false,
        blend: Blend::Over,
        sliders: &[
            ("Speed", 0.0, 3.0, 1.0),
            ("Count", 1.0, 20.0, 6.0),
            ("Bend", 0.0, 1.5, 0.7),
            ("Shine", 0.05, 1.0, 0.35),
        ],
    },
    Shape {
        kind: "mist",
        label: "Mist",
        helper: "fn layer_soft(place: vec2f) -> f32 {
    let cell = floor(place);
    let part = fract(place) * fract(place) * (3.0 - 2.0 * fract(place));
    let top = mix(layer_chance(cell), layer_chance(cell + vec2f(1.0, 0.0)), part.x);
    let bottom = mix(layer_chance(cell + vec2f(0.0, 1.0)), layer_chance(cell + vec2f(1.0, 1.0)), part.x);
    return mix(top, bottom, part.y);
}

fn layer_mist(at: vec2f, size: vec2f, time: f32, count: f32, gaps: f32, detail: f32) -> vec2f {
    let place = vec2f(at.x, at.y * size.y / size.x) * count + vec2f(time * 0.15, time * 0.05);
    let wide = layer_soft(place);
    let fine = layer_soft(place * 2.7 - vec2f(time * 0.1, 0.0));
    let cloud = mix(wide, fine, detail * 0.5);
    return vec2f(smoothstep(gaps, 1.0, cloud), fine);
}
",
        uses_chance: true,
        blend: Blend::Over,
        sliders: &[
            ("Speed", 0.0, 3.0, 1.0),
            ("Size", 1.0, 12.0, 3.0),
            ("Gaps", 0.0, 0.9, 0.3),
            ("Detail", 0.0, 1.0, 0.6),
        ],
    },
    Shape {
        kind: "stars",
        label: "Stars",
        helper: "fn layer_stars(at: vec2f, size: vec2f, time: f32, count: f32, rise: f32, width: f32) -> vec2f {
    let moved = vec2f(at.x, at.y * size.y / size.x) * count + vec2f(count * 0.4, time * rise);
    let cell = floor(moved);
    let seed = layer_chance(cell);
    let center = vec2f(0.3 + 0.4 * seed + 0.15 * sin(time + seed * 6.28), 0.5);
    let flicker = 0.6 + 0.4 * sin(time * 2.0 + seed * 40.0);
    let light = (1.0 - smoothstep(0.0, width, distance(fract(moved), center))) * flicker * step(0.55, seed);
    return vec2f(light, light);
}
",
        uses_chance: true,
        blend: Blend::Add,
        sliders: &[
            ("Speed", 0.0, 3.0, 1.0),
            ("Count", 2.0, 40.0, 9.0),
            ("Rise", -2.0, 2.0, 0.25),
            ("Size", 0.02, 0.4, 0.12),
        ],
    },
    Shape {
        kind: "rain",
        label: "Rain",
        helper: "fn layer_rain(at: vec2f, size: vec2f, time: f32, count: f32, slant: f32, streak: f32) -> vec2f {
    let across = (at.x + at.y * slant) * count;
    let column = floor(across);
    let seed = layer_chance(vec2f(column, 7.0));
    let fall = fract(at.y * 1.5 - time * (0.6 + 0.6 * seed) + seed * 10.0);
    let drop = smoothstep(1.0 - streak, 1.0, fall) * (1.0 - smoothstep(0.98, 1.0, fall));
    let light = drop * (1.0 - smoothstep(0.02, 0.2, abs(fract(across) - 0.5)));
    return vec2f(light, seed);
}
",
        uses_chance: true,
        blend: Blend::Over,
        sliders: &[
            ("Speed", 0.0, 3.0, 1.0),
            ("Drops", 4.0, 80.0, 30.0),
            ("Slant", -0.6, 0.6, 0.1),
            ("Length", 0.05, 0.9, 0.3),
        ],
    },
    Shape {
        kind: "rays",
        label: "Light rays",
        helper: "fn layer_rays(at: vec2f, size: vec2f, time: f32, place: f32, count: f32, reach: f32) -> vec2f {
    let away = vec2f((at.x - place) * size.x / size.y, at.y + 0.15);
    let angle = atan2(away.x, away.y);
    let beams = 0.5 + 0.3 * sin(angle * count + time * 0.4) + 0.2 * sin(angle * count * 1.7 - time * 0.25);
    let light = beams * (1.0 - smoothstep(0.0, reach, length(away)));
    return vec2f(light, length(away));
}
",
        uses_chance: false,
        blend: Blend::Screen,
        sliders: &[
            ("Speed", 0.0, 3.0, 1.0),
            ("Position", -0.2, 1.2, 0.3),
            ("Count", 2.0, 40.0, 14.0),
            ("Reach", 0.2, 2.0, 1.1),
        ],
    },
    Shape {
        kind: "gradient",
        label: "Gradient",
        helper: "fn layer_gradient(at: vec2f, size: vec2f, time: f32, middle: f32, top: f32, bottom: f32) -> vec2f {
    let drift = sin(time * 0.3) * 0.08 * min(time, 1.0);
    let tone = smoothstep(middle - 0.5, middle + 0.5, at.y + drift);
    return vec2f(mix(top, bottom, at.y), tone);
}
",
        uses_chance: false,
        blend: Blend::Over,
        sliders: &[
            ("Speed", 0.0, 3.0, 0.0),
            ("Middle", 0.0, 1.0, 0.5),
            ("Top", 0.0, 1.0, 1.0),
            ("Bottom", 0.0, 1.0, 1.0),
        ],
    },
];

const BLENDS: [(Blend, &str, &str); 4] = [
    (Blend::Over, "over", "source + under * (1.0 - source.a)"),
    (Blend::Add, "add", "under + source"),
    (Blend::Screen, "screen", "under + source - under * source"),
    (
        Blend::Multiply,
        "multiply",
        "source * (1.0 - under.a) + under * (1.0 - source.a) + source * under",
    ),
];

fn shape(kind: &str) -> Option<&'static Shape> {
    SHAPES.iter().find(|shape| shape.kind == kind)
}

fn blend_name(blend: Blend) -> &'static str {
    BLENDS
        .iter()
        .find(|(known, ..)| *known == blend)
        .map_or("over", |(_, name, _)| name)
}

/// The layers the studio offers, and how many a shader may have.
pub fn choices() -> Choices {
    Choices {
        most: MOST_LAYERS,
        kinds: SHAPES
            .iter()
            .map(|shape| Kind {
                kind: shape.kind,
                label: shape.label,
                blend: shape.blend,
                sliders: shape
                    .sliders
                    .iter()
                    .map(|&(label, min, max, start)| Slider {
                        label,
                        min,
                        max,
                        start,
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn helpers(layers: &[Layer]) -> String {
    let used: Vec<&Shape> = SHAPES
        .iter()
        .filter(|shape| layers.iter().any(|layer| layer.kind == shape.kind))
        .collect();
    let chance = used.iter().any(|shape| shape.uses_chance).then_some(CHANCE);
    let mut parts: Vec<String> = chance
        .into_iter()
        .chain(used.iter().map(|shape| shape.helper))
        .map(str::to_owned)
        .collect();

    for (blend, name, formula) in BLENDS {
        if layers.iter().any(|layer| layer.blend == blend) {
            parts.push(format!(
                "fn blend_{name}(under: vec4f, shape: vec2f, first: vec3f, second: vec3f, strength: f32) -> vec4f {{
    let light = clamp(shape.x, 0.0, 1.0) * strength;
    let source = vec4f(mix(first, second, clamp(shape.y, 0.0, 1.0)) * light, light);
    return min({formula}, vec4f(1.0));
}}
"
            ));
        }
    }

    parts.join("\n")
}

fn step(layer: &Layer) -> String {
    let blend = blend_name(layer.blend);
    let strength = layer.strength;

    let Some(shape) = shape(&layer.kind) else {
        return format!(
            "{TAKE_OWN}    picture = blend_{blend}(picture, {OWN_SHAPE}, {strength:.2});\n"
        );
    };

    let number = |index: usize| {
        let (_, min, max, start) = shape.sliders[index];

        layer
            .values
            .get(index)
            .map_or(start, |value| value.clamp(min, max))
    };

    let [first, second] = layer.colors;

    format!(
        "    picture = blend_{blend}(picture, layer_{}(at, size, time * {:.2}, {:.2}, {:.2}, {:.2}), theme_color({first}), theme_color({second}), {strength:.2});\n",
        shape.kind,
        number(0),
        number(1),
        number(2),
        number(3),
    )
}

/// The code of a shader that paints these layers, the first at the back.
pub fn write(layers: &[Layer]) -> Result<String, String> {
    if layers.len() > MOST_LAYERS {
        return Err(format!("A background can have {MOST_LAYERS} layers"));
    }

    if layers.iter().filter(|layer| layer.kind == OWN).count() > 1 {
        return Err("Only one layer can hold your own code".to_owned());
    }

    let mut code = String::new();

    if let Some(own) = layers.iter().find(|layer| layer.kind == OWN) {
        let _ = write!(code, "{}\n\n", own.code.trim_end());
    }

    let helpers = helpers(layers);

    if !helpers.is_empty() {
        let _ = writeln!(code, "{helpers}");
    }

    code.push_str(PAINT);
    code.push_str(BEGIN);

    for layer in layers {
        code.push_str(&step(layer));
    }

    code.push_str(END);

    Ok(code)
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse().ok()
}

fn blend_of(line: &str) -> Option<(Blend, &str)> {
    let call = line.strip_prefix("    picture = blend_")?;
    let (name, rest) = call.split_once("(picture, ")?;
    let (blend, ..) = BLENDS.iter().find(|(_, known, _)| *known == name)?;

    Some((*blend, rest.strip_suffix(");")?))
}

fn read_shape(line: &str) -> Option<Layer> {
    let (blend, rest) = blend_of(line)?;
    let (kind, rest) = rest
        .strip_prefix("layer_")?
        .split_once("(at, size, time * ")?;
    let (values, rest) = rest.split_once("), theme_color(")?;
    let (first, rest) = rest.split_once("), theme_color(")?;
    let (second, strength) = rest.split_once("), ")?;

    Some(Layer {
        kind: shape(kind)?.kind.to_owned(),
        values: values.split(", ").map(number).collect::<Option<_>>()?,
        colors: [first.parse().ok()?, second.parse().ok()?],
        strength: number(strength)?,
        blend,
        code: String::new(),
    })
}

fn read_own(line: &str) -> Option<Layer> {
    let (blend, rest) = blend_of(line)?;

    Some(Layer {
        kind: OWN.to_owned(),
        values: Vec::new(),
        colors: [0, 0],
        strength: number(rest.strip_prefix(OWN_SHAPE)?.strip_prefix(", ")?)?,
        blend,
        code: String::new(),
    })
}

fn read_layers(code: &str) -> Option<Vec<Layer>> {
    let at = code.rfind(PAINT)?;
    let body = code[at..]
        .strip_prefix(PAINT)?
        .strip_prefix(BEGIN)?
        .strip_suffix(END)?;
    let mut layers = Vec::new();
    let mut lines = body.lines();

    while let Some(line) = lines.next() {
        layers.push(if line == TAKE_OWN.trim_end() {
            read_own(lines.next()?)?
        } else {
            read_shape(line)?
        });
    }

    let before = code[..at].trim_end();
    let own = before
        .strip_suffix(helpers(&layers).trim_end())?
        .trim_end()
        .to_owned();

    if let Some(layer) = layers.iter_mut().find(|layer| layer.kind == OWN) {
        layer.code = own;
    }

    (write(&layers).as_deref() == Ok(code)).then_some(layers)
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn renamed(code: &str, from: &str, to: &str) -> String {
    let mut text = String::with_capacity(code.len());
    let mut rest = code;

    while let Some(at) = rest.find(from) {
        let end = at + from.len();
        let before = rest[..at]
            .bytes()
            .next_back()
            .or_else(|| text.bytes().next_back());
        let is_whole = before.is_none_or(|byte| !is_word(byte) && byte != b'.')
            && rest.as_bytes().get(end).is_none_or(|byte| !is_word(*byte));
        text.push_str(&rest[..at]);
        text.push_str(if is_whole { to } else { from });
        rest = &rest[end..];
    }

    text.push_str(rest);

    text
}

fn functions(code: &str) -> Vec<&str> {
    code.split("fn ")
        .skip(1)
        .filter_map(|rest| rest.split_once('('))
        .map(|(name, _)| name.trim())
        .collect()
}

/// Code written by hand as one layer. Its functions get names of their own, so new layers can stand beside it.
fn owned(code: &str) -> Layer {
    let mut own = code.trim_end().to_owned();

    let is_taken = |name: &str| {
        name == "paint"
            || name == OWN_PAINT
            || name.starts_with("layer_")
            || name.starts_with("blend_")
    };

    let mut taken: Vec<String> = functions(code)
        .into_iter()
        .filter(|name| is_taken(name))
        .map(str::to_owned)
        .collect();
    taken.sort_by_key(|name| core::cmp::Reverse(name.len()));

    for name in taken {
        own = renamed(&own, &name, &format!("own_{name}"));
    }

    Layer {
        kind: OWN.to_owned(),
        values: Vec::new(),
        colors: [0, 0],
        strength: 1.0,
        blend: Blend::Over,
        code: own,
    }
}

/// The layers of a shader. Code these layers did not write is one layer of its own.
pub fn read(code: &str) -> Vec<Layer> {
    read_layers(code).unwrap_or_else(|| vec![owned(code)])
}

#[cfg(test)]
mod tests {
    use astral_shader::{LONGEST, problem};

    use super::{Blend, Layer, MOST_LAYERS, OWN, SHAPES, choices, read, write};

    fn layer(
        kind: &str,
        values: [f64; 4],
        colors: [usize; 2],
        strength: f64,
        blend: Blend,
    ) -> Layer {
        Layer {
            kind: kind.to_owned(),
            values: values.to_vec(),
            colors,
            strength,
            blend,
            code: String::new(),
        }
    }

    fn started(kind: &str) -> Layer {
        let choices = choices();
        let kind = choices
            .kinds
            .iter()
            .find(|known| known.kind == kind)
            .unwrap();

        Layer {
            kind: kind.kind.to_owned(),
            values: kind.sliders.iter().map(|slider| slider.start).collect(),
            colors: [0, 1],
            strength: 1.0,
            blend: kind.blend,
            code: String::new(),
        }
    }

    fn checked(layers: &[Layer]) -> String {
        let code = write(layers).unwrap();
        assert_eq!(problem(&code), None, "{code}");
        assert!(code.len() < LONGEST, "{}", code.len());
        assert_eq!(read(&code), layers);

        code
    }

    #[test]
    fn the_catalog_shaders_can_be_rebuilt() {
        let aurora = [
            layer("waves", [1.0, 0.34, 0.34, 26.0], [0, 0], 1.0, Blend::Add),
            layer("waves", [0.7, 0.62, 0.34, 26.0], [1, 1], 1.0, Blend::Add),
        ];
        let tide = [
            layer("gradient", [0.0, 0.5, 1.0, 0.6], [0, 0], 1.0, Blend::Over),
            layer("ripples", [1.0, 6.0, 0.7, 0.35], [1, 1], 1.0, Blend::Over),
        ];
        let embers = [
            layer("stars", [0.6, 9.0, 0.25, 0.12], [0, 0], 0.6, Blend::Add),
            layer("stars", [1.0, 5.0, 0.25, 0.12], [0, 1], 1.0, Blend::Add),
        ];

        for layers in [aurora, tide, embers] {
            checked(&layers);
        }
    }

    #[test]
    fn every_kind_and_blend_can_be_drawn_and_read_back() {
        for shape in &SHAPES {
            for blend in [Blend::Over, Blend::Add, Blend::Screen, Blend::Multiply] {
                let mut layer = started(shape.kind);
                layer.blend = blend;
                checked(&[layer]);
            }
        }

        let all: Vec<Layer> = SHAPES[..MOST_LAYERS]
            .iter()
            .map(|shape| started(shape.kind))
            .collect();
        checked(&all);
        checked(&[]);
        assert!(write(&vec![started("rain"); MOST_LAYERS + 1]).is_err());
    }

    #[test]
    fn code_by_hand_becomes_one_layer_that_others_can_join() {
        let by_hand = include_str!("../../../packages/addons/shaders/ember-drift/shader.wgsl");
        let layers = read(by_hand);
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].kind, OWN);

        let joined = [started("mist"), layers[0].clone(), started("rays")];
        let code = checked(&joined);

        let changed = code
            .replace("* 4375.85", "* 4375.95")
            .replace("0.65", "0.6");
        let again = read(&changed);
        assert_eq!(again.len(), 1);
        checked(&[again[0].clone(), started("stars")]);
    }
}
