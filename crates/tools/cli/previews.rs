use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use astral_core::settings::navigator::open_routes;
use astral_core::support::translations::tr;
use astral_graphics::picture_file;
use astral_graphics::typeface::Typeface;
use astral_phone::Simulator;
use astral_phone::hunt::Attempt;
use astral_phone::hunt::effect::{Effect, Search};
use astral_tools_checks::site_addons::{bundle_parts, part_kind};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::studio_phone::{Look, copy_plugin, start_phone};
use crate::{preview_card, preview_pages, preview_sounds, repo, studio_screenshot};

pub const USAGE: &str = "usage: astral previews <one <kind> <folder> <output folder> | find <seconds> <seed> <plugin folder> <output folder> | try <steps as JSON> <plugin folder> <output folder> | all <pages folder> <folder of earlier pictures>>";
const PUBLISHER: &str = "astral.";
pub const CARD: &str = "card.png";
const SCENE: &str = include_str!("preview_scene.toml");
const STEPS: &str = include_str!("preview_steps.toml");
const NOT_FOUND: &str = "";
const THEME: &str = "theme";
const THEME_FILE: &str = "theme.toml";
const BUNDLE: &str = "bundle";
const SHADER_FILE: &str = "shader.wgsl";
const PLUGIN: &str = "plugin";
const DARK: &str = "dark";
const LIGHT: &str = "light";
const STATUS_ICONS: &str = "preview://status";
const SYSTEM_FONTS: [&str; 2] = ["/System/Library/Fonts", "/Library/Fonts"];
const MORNING_MS: f64 = 1_798_796_460_000.0;
const SOUND_PACK: &str = "sound-pack";
const COMPARED: [(&str, bool); 2] = [("1-off.webp", false), ("2-on.webp", true)];
const LEAST_CHANGED: usize = 400;
const PACK_STYLES: [(u16, &str); 4] = [
    (800, "ExtraBold"),
    (700, "Bold"),
    (600, "Semibold"),
    (500, "Medium"),
];
const SETTINGS: &str = "settings";
const WIDTH: u32 = 590;
const LIST_WIDTH: u32 = 786;
const LIST_RATIO: f64 = 0.41;
const LIST_PICTURE: &str = "list.webp";
const SEED: u64 = 1;
const LONGEST_SEARCH: Duration = Duration::from_secs(90);
const SETTLE_MS: f64 = 600.0;
const SETTLE_TICKS: usize = 30;
const COLLECTION: &[u8] = b"ttcf";
const DIRECTORY: usize = 12;
const TABLE: usize = 16;
const LEFT_OUT: [&str; 2] = ["signature", "main.luac"];
const LARGEST_SENT: usize = 1 << 20;

#[derive(Deserialize)]
struct Scene {
    plugins_start: String,
    channel: String,
    messages: Vec<Said>,
    shots: BTreeMap<String, Vec<Shot>>,
}

#[derive(Deserialize)]
struct Said {
    user: String,
    content: String,
    kind: Option<String>,
}

#[derive(Deserialize)]
struct Shot {
    name: String,
    open: String,
    #[serde(default)]
    theme: String,
    #[serde(default)]
    without: bool,
    list: Option<f64>,
}

fn with_status_bar(tree: &Value, light: bool) -> Value {
    let ink = if light { "#000000ff" } else { "#ffffffff" };
    let all = json!({ "width": "fill", "height": "fill" });

    json!({
        "kind": "view",
        "props": all,
        "children": [
            tree,
            { "kind": "view", "props": all, "children": [
                { "kind": "text", "props": {
                    "text": "9:41", "fontSize": 17, "fontWeight": "semibold", "color": ink,
                    "absolute": true, "margin": [52, 19, 0, 0],
                }, "children": [] },
                { "kind": "image", "props": {
                    "uri": STATUS_ICONS, "width": 78, "height": 13, "tint": ink,
                    "absolute": true, "margin": [285, 23, 0, 0],
                }, "children": [] },
            ] },
        ],
    })
}

fn number(file: &[u8], at: usize) -> Option<usize> {
    let bytes: [u8; 4] = file.get(at..at + 4)?.try_into().ok()?;

    usize::try_from(u32::from_be_bytes(bytes)).ok()
}

fn font_at(file: &[u8], start: usize) -> Option<Vec<u8>> {
    let count: [u8; 2] = file.get(start + 4..start + 6)?.try_into().ok()?;
    let tables = usize::from(u16::from_be_bytes(count));
    let mut font = file
        .get(start..start + DIRECTORY + tables * TABLE)?
        .to_vec();

    for table in 0..tables {
        let entry = DIRECTORY + table * TABLE;
        let [offset, length] = [8, 12].map(|field| number(file, start + entry + field));
        let (offset, length) = (offset?, length?);
        let place = u32::try_from(font.len()).ok()?;
        font[entry + 8..entry + 12].copy_from_slice(&place.to_be_bytes());
        font.extend_from_slice(file.get(offset..offset + length)?);
        font.resize(font.len().next_multiple_of(4), 0);
    }

    Some(font)
}

fn fonts_in(file: &[u8]) -> Vec<Vec<u8>> {
    if !file.starts_with(COLLECTION) {
        return vec![file.to_vec()];
    }

    (0..number(file, 8).unwrap_or_default())
        .filter_map(|index| font_at(file, number(file, DIRECTORY + index * 4)?))
        .collect()
}

fn system_font(name: &str) -> Option<Vec<u8>> {
    SYSTEM_FONTS
        .iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let family = name.split('-').next().unwrap_or(name);

            stem.replace(' ', "") == family
        })
        .flat_map(|path| {
            std::fs::read(path)
                .map(|file| fonts_in(&file))
                .unwrap_or_default()
        })
        .find(|font| {
            Typeface::parse(font)
                .and_then(|face| face.postscript_name())
                .is_some_and(|found| found == name)
        })
}

fn pack_face(weight: u16, italic: bool) -> Option<Vec<u8>> {
    let style = PACK_STYLES
        .iter()
        .find(|(heaviness, _)| *heaviness == weight)
        .map_or("Normal", |(_, style)| *style);
    let slant = if italic { "Italic" } else { "" };
    let found = astral_core::app::fonts::replacement(&format!("ggsans-{style}{slant}"))?;

    if found.face.file.is_empty() {
        system_font(&found.face.name)
    } else {
        std::fs::read(found.face.file).ok()
    }
}

fn files_in(folder: &Path, prefix: &str) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    crate::files::walk(folder, &|_| false, &mut |file| {
        if let Ok(inside) = file.strip_prefix(folder) {
            found.push((format!("{prefix}{}", inside.display()), file.to_owned()));
        }
    });

    found
}

fn draft_files(kind: &str, path: &Path) -> Vec<(String, PathBuf)> {
    match kind {
        THEME => vec![(THEME_FILE.to_owned(), path.to_owned())],
        BUNDLE => bundle_parts(path)
            .flat_map(|part| {
                if part.kind == THEME {
                    vec![(THEME_FILE.to_owned(), path.join(THEME_FILE))]
                } else {
                    files_in(&path.join(part.path), part.path)
                }
            })
            .collect(),
        _ => files_in(path, &format!("{kind}/")),
    }
}

fn worn_kinds(kind: &str, path: &Path) -> Vec<&'static str> {
    if kind == BUNDLE {
        bundle_parts(path).map(|part| part.kind).collect()
    } else {
        part_kind(kind).into_iter().collect()
    }
}

fn ask(simulator: &mut Simulator, body: &Value) -> Result<(), String> {
    let reply = simulator.dev(&json!({
        "method": "POST", "route": "/draft", "query": {}, "body": body.to_string(),
    }));

    match reply["body"]["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(()),
    }
}

fn wear(simulator: &mut Simulator, kind: &str, path: &Path) -> Result<(), String> {
    for (name, file) in draft_files(kind, path) {
        if name.ends_with("/signature") {
            continue;
        }

        let bytes = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;

        for (index, part) in bytes.chunks(LARGEST_SENT).enumerate() {
            ask(
                simulator,
                &json!({ "files": [{
                    "path": name, "start": index * LARGEST_SENT, "data": STANDARD.encode(part),
                }] }),
            )?;
        }
    }

    ask(simulator, &json!({ "wear": worn_kinds(kind, path) }))
}

fn shader_source(kind: &str, path: &Path) -> Result<Option<String>, String> {
    draft_files(kind, path)
        .into_iter()
        .find(|(name, _)| name.ends_with(SHADER_FILE))
        .map(|(_, file)| {
            std::fs::read_to_string(&file)
                .map_err(|error| format!("{}: {error}", file.display()))
                .and_then(|paint| astral_core::render::shader::framed(&paint))
        })
        .transpose()
}

fn give_shaders(node: &mut Value, source: &str) {
    if node["props"]["shaderSource"].is_string() {
        node["props"]["shaderSource"] = json!(source);
    }

    for child in node["children"].as_array_mut().into_iter().flatten() {
        give_shaders(child, source);
    }
}

fn without_signing_note(node: &mut Value) {
    let note = tr("ASTRAL_VERSION_UNSIGNED").replace("{version}", "");

    if let Some(text) = node["props"]["text"].as_str()
        && let Some(version) = text.strip_suffix(note.trim_start_matches('v'))
    {
        node["props"]["text"] = json!(version);
    }

    for child in node["children"].as_array_mut().into_iter().flatten() {
        without_signing_note(child);
    }
}

fn source_of(path: &Path, state: &Path) -> Result<String, String> {
    let sources = state.join("source");
    copy_plugin(path, &sources)?;
    let copy = sources
        .join("plugins")
        .join(path.file_name().unwrap_or_default());

    for name in LEFT_OUT {
        let _ = std::fs::remove_file(copy.join(name));
    }

    Ok(copy.to_string_lossy().into_owned())
}

struct Studio {
    simulator: Simulator,
    shader: Option<String>,
    light: bool,
    taken: Vec<Vec<u8>>,
}

impl Studio {
    fn open(kind: &str, path: &Path, state: &Path) -> Result<Self, String> {
        let look = Look {
            theme: DARK.to_owned(),
            started_ms: Some(MORNING_MS),
            ..Look::default()
        };
        let plugins: Vec<String> = (kind == PLUGIN)
            .then(|| source_of(path, state))
            .transpose()?
            .into_iter()
            .collect();
        let mut simulator = start_phone(state, &look, &plugins)?;
        simulator.set_theme(DARK, None);
        astral_text::faces_from(pack_face);

        Ok(Self {
            simulator,
            shader: shader_source(kind, path)?,
            light: false,
            taken: Vec::new(),
        })
    }

    fn settle(&mut self) {
        for _ in 0..SETTLE_TICKS {
            let now_ms = self.simulator.now_ms() + SETTLE_MS / SETTLE_TICKS as f64;
            self.simulator.tick(now_ms);
        }
    }

    fn converse(&mut self, scene: &Scene, kind: &str) -> Result<(), String> {
        let written_for = |said: &&Said| said.kind.as_deref().is_none_or(|only| only == kind);

        for said in scene.messages.iter().filter(written_for) {
            self.simulator.act_as(&json!({
                "kind": "message", "user": said.user, "channel": scene.channel, "content": said.content,
            }))?;
            self.settle();
        }

        Ok(())
    }

    fn open_screen(&mut self, shot: &Shot) -> Result<(), String> {
        let light = shot.theme == LIGHT;

        if light != self.light {
            self.light = light;
            self.simulator.set_dark(!light);
            self.simulator
                .set_theme(if light { LIGHT } else { DARK }, None);
        }

        self.simulator.go_to(&shot.open)?;
        self.settle();

        Ok(())
    }

    fn photograph(&mut self, output: &Path) -> Result<(), String> {
        let mut tree = self
            .simulator
            .phone()
            .tree()
            .ok_or("the phone shows nothing")?;

        if let Some(source) = &self.shader {
            give_shaders(&mut tree, source);
        }

        astral_phone::keep_pushed_in_sheets(&mut tree);
        without_signing_note(&mut tree);

        let shot = studio_screenshot::paint(&with_status_bar(&tree, self.light), false)?;

        for uri in &shot.missing {
            eprintln!("not drawn: {uri}");
        }

        let picture = picture_file::webp(&shot.png, WIDTH)
            .ok_or_else(|| format!("Failed to write {}", output.display()))?;

        self.taken.push(shot.png);

        std::fs::write(output, picture).map_err(|error| format!("{}: {error}", output.display()))
    }

    fn compare(
        &mut self,
        search: &mut Search,
        attempt: &Attempt,
        output: &Path,
    ) -> Result<bool, String> {
        for (name, with_addon) in COMPARED {
            search.show(&mut self.simulator, attempt, with_addon);
            self.photograph(&output.join(name))?;
        }

        let changed = match self.taken.as_slice() {
            [before, after] => picture_file::changed_pixels(before, after).unwrap_or_default(),
            _ => 0,
        };

        if changed >= LEAST_CHANGED {
            return Ok(true);
        }

        for (name, _) in COMPARED {
            std::fs::remove_file(output.join(name)).map_err(|error| error.to_string())?;
        }

        self.taken.clear();

        Ok(false)
    }

    fn look_for(
        &mut self,
        search: &mut Search,
        longest: Duration,
        output: &Path,
    ) -> Result<Option<Attempt>, String> {
        let deadline = Instant::now() + longest;
        search.finish_by(deadline);
        search.look_only();

        while Instant::now() < deadline {
            search.step(&mut self.simulator);

            if let Some(found) = search.report().found.filter(Effect::is_noticed) {
                if self.compare(search, &found.attempt, output)? {
                    return Ok(Some(found.attempt));
                }

                search.pass_over();
            }
        }

        Ok(None)
    }

    fn act(&mut self, plugin: &str, output: &Path) -> Result<bool, String> {
        let known = known_steps(plugin)?;

        if known == Some(None) {
            return Ok(false);
        }

        let mut search = Search::begin(&mut self.simulator, plugin, SEED)?;
        let is_shown = match known.flatten() {
            Some(attempt) => self.compare(&mut search, &attempt, output)?,
            None => self
                .look_for(&mut search, LONGEST_SEARCH, output)?
                .is_some(),
        };
        search.end(&mut self.simulator);

        Ok(is_shown)
    }
}

fn plugin_pictures(
    studio: &mut Studio,
    scene: &Scene,
    name: &str,
    output: &Path,
) -> Result<(), String> {
    let plugin = format!("{PUBLISHER}{name}");
    studio.simulator.go_to(&scene.plugins_start)?;
    studio.settle();

    if studio.act(&plugin, output)? {
        return Ok(());
    }

    studio.simulator.go_to(SETTINGS)?;
    studio.settle();

    if !open_routes(&[format!("{PLUGIN}:{plugin}")]) {
        return Err(format!("{name} has no page"));
    }

    studio.settle();
    studio.photograph(&output.join("1-settings.webp"))
}

pub fn steps_of(kind: &str, identifier: &str) -> Option<String> {
    let known: BTreeMap<String, String> = toml::from_str(STEPS).ok()?;

    known.get(identifier).filter(|_| kind == PLUGIN).cloned()
}

fn known_steps(plugin: &str) -> Result<Option<Option<Attempt>>, String> {
    steps_of(PLUGIN, plugin)
        .map(|steps| {
            if steps == NOT_FOUND {
                return Ok(None);
            }

            serde_json::from_str(&steps)
                .map(Some)
                .map_err(|error| format!("The steps of {plugin}: {error}"))
        })
        .transpose()
}

struct Stage {
    studio: Studio,
    search: Search,
    output: PathBuf,
    plugin: String,
    _state: repo::Scratch,
}

fn staged(folder: &str, output: &str, seed: u64) -> Result<Stage, String> {
    let scene: Scene = toml::from_str(SCENE).map_err(|error| error.to_string())?;
    let path = repo::path(&[folder]);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let plugin = format!("{PUBLISHER}{name}");
    let output = PathBuf::from(output);
    std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let state = repo::scratch()?;
    let mut studio = Studio::open(PLUGIN, &path, &state.0)?;
    studio.converse(&scene, PLUGIN)?;
    studio.simulator.go_to(&scene.plugins_start)?;
    studio.settle();
    let search = Search::begin(&mut studio.simulator, &plugin, seed)?;

    Ok(Stage {
        studio,
        search,
        output,
        plugin,
        _state: state,
    })
}

fn find(arguments: &[String]) -> Result<(), String> {
    let [seconds, seed, folder, output] = arguments else {
        return Err(USAGE.into());
    };
    let seconds: u64 = seconds.parse().map_err(|_| USAGE)?;
    let seed: u64 = seed.parse().map_err(|_| USAGE)?;
    let mut stage = staged(folder, output, seed)?;
    let found = stage.studio.look_for(
        &mut stage.search,
        Duration::from_secs(seconds),
        &stage.output,
    )?;
    stage.search.end(&mut stage.studio.simulator);
    let steps = found
        .map(|attempt| serde_json::to_string(&attempt))
        .transpose()
        .map_err(|error| error.to_string())?
        .unwrap_or_default();
    println!(
        "{} = {}",
        toml::Value::from(stage.plugin),
        toml::Value::from(steps)
    );

    Ok(())
}

fn attempt(arguments: &[String]) -> Result<(), String> {
    let [steps, folder, output] = arguments else {
        return Err(USAGE.into());
    };
    let attempt: Attempt = serde_json::from_str(steps).map_err(|error| error.to_string())?;
    let mut stage = staged(folder, output, SEED)?;

    for (name, with_addon) in COMPARED {
        stage
            .search
            .show(&mut stage.studio.simulator, &attempt, with_addon);
        stage.studio.photograph(&stage.output.join(name))?;
    }

    let changed = match stage.studio.taken.as_slice() {
        [before, after] => picture_file::changed_pixels(before, after).unwrap_or_default(),
        _ => 0,
    };
    let activity = astral_core::lua::host::activity::handle(&json!({}));

    for entry in activity["entries"].as_array().into_iter().flatten() {
        if entry["plugin"] == stage.plugin && !entry["error"].is_null() {
            println!("{}", entry["error"]);
        }
    }

    stage.search.end(&mut stage.studio.simulator);
    println!("{}: {changed} pixels changed", stage.plugin);

    Ok(())
}

fn sound_pictures(folder: &Path, output: &Path) -> Result<(), String> {
    let screen = preview_sounds::draw(folder, &preview_sounds::SCREEN)?;
    let screen = picture_file::webp(&screen, WIDTH).ok_or("Failed to write the sounds")?;
    let card = preview_sounds::draw(folder, &preview_sounds::CARD)?;

    std::fs::write(output.join("1-sounds.webp"), screen)
        .and_then(|()| std::fs::write(output.join(CARD), card))
        .map_err(|error| format!("{}: {error}", output.display()))
}

fn one(arguments: &[String]) -> Result<(), String> {
    let [kind, folder, output] = arguments else {
        return Err(USAGE.into());
    };
    let scene: Scene = toml::from_str(SCENE).map_err(|error| error.to_string())?;
    let path = repo::path(&[folder]);
    let output = Path::new(output);
    std::fs::create_dir_all(output).map_err(|error| error.to_string())?;

    if kind == SOUND_PACK {
        return sound_pictures(&path, output);
    }

    let state = repo::scratch()?;
    let mut studio = Studio::open(kind, &path, &state.0)?;
    studio.converse(&scene, kind)?;

    if kind == PLUGIN {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        plugin_pictures(&mut studio, &scene, &name, output)?;
    }

    let mut is_worn = kind == PLUGIN;

    for (place, shot) in scene.shots.get(kind).into_iter().flatten().enumerate() {
        if !is_worn && !shot.without {
            wear(&mut studio.simulator, kind, &path)?;
            is_worn = true;
        }

        studio.open_screen(shot)?;
        studio.photograph(&output.join(format!("{}-{}.webp", place + 1, shot.name)))?;

        if let Some((from, taken)) = shot.list.zip(studio.taken.last()) {
            let strip = picture_file::strip(taken, from, LIST_RATIO, LIST_WIDTH)
                .ok_or("Failed to cut the list picture")?;
            std::fs::write(output.join(LIST_PICTURE), strip).map_err(|error| error.to_string())?;
        }
    }

    std::fs::write(
        output.join(CARD),
        preview_card::draw(&studio.taken, kind == PLUGIN)?,
    )
    .map_err(|error| format!("{}: {error}", output.display()))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("one") => one(&arguments[1..]),
        Some("find") => find(&arguments[1..]),
        Some("try") => attempt(&arguments[1..]),
        Some("all") => preview_pages::all(&arguments[1..]),
        _ => Err(USAGE.into()),
    }
}
