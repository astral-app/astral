use std::f64::consts::TAU;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use astral_addon_rules::AddonKind;

const PICTURE_SIZE: u32 = 72;
const RATE: u32 = 22_050;
const TONE_HERTZ: f64 = 880.0;
const TONE_SECONDS: f64 = 0.25;

const COLORS: &str = r##"[colors]
FF5865F2 = "FF8B5CF6"
FFFBFBFB = "FFF5F3FF"

[background]
gradient = ["#1B1030", "#0F0A1C"]
"##;

const FACES: &str = r#"[faces]
normal = "Georgia"
bold = "Georgia-Bold"
normal_italic = "Georgia-Italic"
bold_italic = "Georgia-BoldItalic"
heading = "Georgia-Bold"
heading_italic = "Georgia-BoldItalic"
"#;

const PAINT: &str = r"fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    let drift = 0.5 + 0.5 * sin(at.y * 3.0 + time * 0.4);
    let color = mix(theme_color(0), theme_color(1), drift);
    return vec4f(color, 0.35);
}
";

pub struct Starter {
    pub name: &'static str,
    pub kind: AddonKind,
    pub folder: &'static str,
}

pub const STARTERS: [Starter; 7] = [
    starter("theme", AddonKind::Theme, "themes"),
    starter("icon-pack", AddonKind::Pack, "icon-packs"),
    starter("emoji-pack", AddonKind::Pack, "emoji-packs"),
    starter("font-pack", AddonKind::Pack, "font-packs"),
    starter("sound-pack", AddonKind::Pack, "sound-packs"),
    starter("shader", AddonKind::Pack, "shaders"),
    starter("bundle", AddonKind::Bundle, "bundles"),
];

const fn starter(name: &'static str, kind: AddonKind, folder: &'static str) -> Starter {
    Starter { name, kind, folder }
}

pub fn starter_named(name: &str) -> Option<&'static Starter> {
    STARTERS.iter().find(|starter| starter.name == name)
}

type Files = Vec<(String, Vec<u8>)>;

struct Details<'a> {
    id: &'a str,
    name: &'a str,
    author: &'a str,
}

impl Details<'_> {
    fn manifest(&self, what: &str, body: &str) -> Vec<u8> {
        let gap = if body.is_empty() { "" } else { "\n" };

        format!(
            "id = {:?}\nname = {:?}\ndescription = \"Describe what this {what} looks or sounds like.\"\nversion = \"0.0.1\"\n{gap}{body}\n[[authors]]\nname = {:?}\n",
            self.id, self.name, self.author
        )
        .into_bytes()
    }
}

impl Starter {
    pub fn files(&self, id: &str, name: &str, author: &str) -> Files {
        let details = Details { id, name, author };
        let manifest = |body: &str| details.manifest(&self.name.replace('-', " "), body);

        match self.name {
            "theme" => vec![(format!("{id}.toml"), manifest(COLORS))],
            "bundle" => bundle(&details),
            name => part(name, manifest(body_of(name))),
        }
    }

    /// Where the addon goes inside `parent`: a theme is one file, everything else a folder.
    pub fn path(&self, parent: &Path, id: &str) -> PathBuf {
        match self.kind {
            AddonKind::Theme => parent.join(format!("{id}.toml")),
            _ => parent.join(id),
        }
    }
}

fn body_of(name: &str) -> &'static str {
    match name {
        "font-pack" => FACES,
        "shader" => "speed = 1.0\nopacity = 0.5\n",
        "sound-pack" => "volume = 0.8\n",
        _ => "",
    }
}

fn part(name: &str, manifest: Vec<u8>) -> Files {
    let mut files = vec![("manifest.toml".to_owned(), manifest)];

    files.extend(match name {
        "icon-pack" => Some((
            "icons/ic_mana_settings@3x.png".to_owned(),
            picture([255; 3]),
        )),
        "emoji-pack" => Some(("emoji/1f7e3.png".to_owned(), picture([139, 92, 246]))),
        "sound-pack" => Some(("sounds/message1.wav".to_owned(), tone())),
        "shader" => Some(("shader.wgsl".to_owned(), PAINT.into())),
        _ => None,
    });

    files
}

fn bundle(details: &Details) -> Files {
    let mut files = vec![
        ("manifest.toml".to_owned(), details.manifest("bundle", "")),
        ("theme.toml".to_owned(), details.manifest("theme", COLORS)),
    ];

    for name in ["sound-pack", "shader"] {
        let manifest = details.manifest(&name.replace('-', " "), body_of(name));
        files.extend(
            part(name, manifest)
                .into_iter()
                .map(|(path, contents)| (format!("{name}/{path}"), contents)),
        );
    }

    files
}

fn chunk(png: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    let mut checksum = flate2::Crc::new();
    checksum.update(&kind);
    checksum.update(data);

    png.extend(u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    png.extend(kind);
    png.extend(data);
    png.extend(checksum.sum().to_be_bytes());
}

/// A filled circle on nothing, as a PNG to draw over.
fn picture(color: [u8; 3]) -> Vec<u8> {
    let middle = f64::from(PICTURE_SIZE - 1) / 2.0;
    let radius = f64::from(PICTURE_SIZE) * 0.42;
    let mut rows = Vec::new();

    for y in 0..PICTURE_SIZE {
        rows.push(0);

        for x in 0..PICTURE_SIZE {
            let distance = (f64::from(x) - middle).hypot(f64::from(y) - middle);
            let inside = (radius + 0.5 - distance).clamp(0.0, 1.0);
            rows.extend(color);
            rows.push((inside * 255.0).round() as u8);
        }
    }

    let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    packed.write_all(&rows).expect("memory takes every byte");

    let size = PICTURE_SIZE.to_be_bytes();
    let header = [&size[..], &size[..], &[8, 6, 0, 0, 0]].concat();
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, *b"IHDR", &header);
    chunk(
        &mut png,
        *b"IDAT",
        &packed.finish().expect("memory takes every byte"),
    );
    chunk(&mut png, *b"IEND", &[]);

    png
}

/// A short soft note, as a WAV to record over.
fn tone() -> Vec<u8> {
    let count = (f64::from(RATE) * TONE_SECONDS) as u32;
    let bytes = count * 2;
    let mut wav = Vec::new();

    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());

    for index in 0..count {
        let at = f64::from(index) / f64::from(RATE);
        let fade = (1.0 - at / TONE_SECONDS).powi(2);
        let level = (at * TONE_HERTZ * TAU).sin() * fade * 0.4;
        wav.extend(((level * f64::from(i16::MAX)) as i16).to_le_bytes());
    }

    wav
}
