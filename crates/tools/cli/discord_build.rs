use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::flags::Flags;
use crate::parity;
use crate::phoenix_palette::Themes;
use crate::studio_phone::{Look, start_phone};
use crate::{discord_strings, phoenix_palette, repo};

const BUILD: &str = "apps/web/src/studio/discord-build.toml";
const ARCHIVE: &str = "apps/web/public/discord-builds";
const ARCHIVE_INDEX: &str = "apps/web/src/studio/discord-builds.toml";
const PALETTES: [&str; 2] = [
    "docs/themes/palettes/phoenix-tokens.toml",
    "docs/themes/palettes/phoenix-tokens-android.toml",
];
const STRINGS: &str = "apps/web/public/discord-strings";
const CAPTURED_LOCALE: &str = "en-GB";
const SHOWN: usize = 60;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub build: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Surface {
    pub controls: BTreeSet<String>,
    pub texts: BTreeMap<String, String>,
    pub colors: BTreeMap<String, String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub name: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Default)]
pub struct Differences {
    pub controls: Vec<Change>,
    pub texts: Vec<Change>,
    pub colors: Vec<Change>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Shown {
    pub controls: BTreeSet<String>,
    pub texts: BTreeSet<String>,
}

pub type Screens = BTreeMap<String, Shown>;

fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<Change> {
    before
        .keys()
        .chain(after.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|name| before.get(*name) != after.get(*name))
        .map(|name| Change {
            name: name.clone(),
            before: before.get(name).cloned(),
            after: after.get(name).cloned(),
        })
        .collect()
}

fn named(controls: &BTreeSet<String>) -> BTreeMap<String, String> {
    controls
        .iter()
        .map(|name| (name.clone(), name.clone()))
        .collect()
}

pub fn compare(before: &Surface, after: &Surface) -> Differences {
    Differences {
        controls: changes(&named(&before.controls), &named(&after.controls)),
        texts: changes(&before.texts, &after.texts),
        colors: changes(&before.colors, &after.colors),
    }
}

fn is_drawn(shown: &Shown, control: &str) -> bool {
    if control.ends_with([':', '-', '.']) {
        return shown.controls.iter().any(|name| name.starts_with(control));
    }

    shown.controls.contains(control)
}

pub fn outdated(screens: &Screens, differences: &Differences) -> BTreeMap<String, Vec<String>> {
    let mut outdated: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (route, shown) in screens {
        let gone = differences
            .controls
            .iter()
            .filter(|change| change.after.is_none() && is_drawn(shown, &change.name))
            .map(|change| format!("`{}` is gone", change.name));
        let reworded = differences.texts.iter().filter_map(|change| {
            let before = change.before.as_ref()?;

            shown.texts.contains(before).then(|| match &change.after {
                Some(after) => format!("“{before}” is now “{after}”"),
                None => format!("“{before}” is gone"),
            })
        });
        let reasons: Vec<String> = gone.chain(reworded).collect();

        if !reasons.is_empty() {
            outdated.insert(route.clone(), reasons);
        }
    }

    outdated
}

fn write_list(report: &mut String, title: &str, lines: &[String]) {
    if lines.is_empty() {
        return;
    }

    let _ = writeln!(report, "\n### {title} ({})\n", lines.len());

    for line in lines.iter().take(SHOWN) {
        let _ = writeln!(report, "- {}", line.replace('\n', " "));
    }

    if lines.len() > SHOWN {
        let _ = writeln!(report, "- and {} more", lines.len() - SHOWN);
    }
}

fn describe(change: &Change) -> String {
    match (&change.before, &change.after) {
        (Some(before), Some(after)) => format!("`{}`: {before} → {after}", change.name),
        (None, Some(after)) => format!("`{}`: new, {after}", change.name),
        (Some(before), None) => format!("`{}`: gone, was {before}", change.name),
        (None, None) => change.name.clone(),
    }
}

pub fn report(
    before: &Release,
    after: &Release,
    differences: &Differences,
    screens: &Screens,
) -> String {
    let mut report = format!(
        "## Discord {} ({}) next to {} ({}), which the studio matches\n",
        after.version, after.build, before.version, before.build
    );
    let names = |added: bool| -> Vec<String> {
        differences
            .controls
            .iter()
            .filter(|change| change.before.is_none() == added)
            .map(|change| format!("`{}`", change.name))
            .collect()
    };
    let again: Vec<String> = outdated(screens, differences)
        .iter()
        .map(|(route, reasons)| format!("`{route}`: {}", reasons.join("; ")))
        .collect();
    let colors: Vec<String> = differences.colors.iter().map(describe).collect();
    let (reworded, other): (Vec<&Change>, Vec<&Change>) = differences
        .texts
        .iter()
        .partition(|change| change.before.is_some() && change.after.is_some());
    let reworded: Vec<String> = reworded
        .iter()
        .map(|change| {
            format!(
                "“{}” → “{}”",
                change.before.as_deref().unwrap_or_default(),
                change.after.as_deref().unwrap_or_default()
            )
        })
        .collect();
    let added = other
        .iter()
        .filter(|change| change.before.is_none())
        .count();

    if differences.controls.is_empty()
        && differences.texts.is_empty()
        && differences.colors.is_empty()
    {
        report.push_str("\nNo control, text or colour the studio knows about changed.\n");
        return report;
    }

    write_list(&mut report, "Screens to record again", &again);
    write_list(&mut report, "New controls", &names(true));
    write_list(&mut report, "Controls that are gone", &names(false));
    write_list(&mut report, "Changed colours", &colors);
    write_list(&mut report, "Reworded texts", &reworded);
    let _ = writeln!(
        report,
        "\n{added} texts are new and {} are gone.",
        other.len() - added
    );
    report
}

fn flat(themes: &Themes, names: &[String]) -> BTreeMap<String, String> {
    themes
        .iter()
        .flat_map(|(theme, colors)| {
            names.iter().zip(colors).map(move |(name, color)| {
                (format!("{name} ({theme})"), phoenix_palette::hex(*color))
            })
        })
        .collect()
}

fn recorded() -> Result<Surface, String> {
    let path = Path::new(STRINGS).join(format!("{CAPTURED_LOCALE}.bin"));
    let packed = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let reference = phoenix_palette::recorded()?;

    Ok(Surface {
        controls: parity::known_controls()?.into_iter().collect(),
        texts: postcard::from_bytes(&packed).map_err(|error| error.to_string())?,
        colors: flat(&reference.themes, &reference.names),
    })
}

fn shipped(ipa: &Path) -> Result<Surface, String> {
    let phoenix = phoenix_palette::binary(ipa)?;
    let extracted = phoenix_palette::extract_like_recorded(&phoenix)?;
    let mut locales = discord_strings::read_locales(ipa)?;

    Ok(Surface {
        controls: astral_tools_build::controls::named_controls(&phoenix)
            .into_iter()
            .collect(),
        texts: locales.remove(CAPTURED_LOCALE).unwrap_or_default(),
        colors: flat(&extracted.themes, &extracted.names),
    })
}

fn note_shown(node: &Value, shown: &mut Shown) {
    match node {
        Value::String(text) => {
            shown.texts.insert(text.clone());
        }
        Value::Array(items) => items.iter().for_each(|item| note_shown(item, shown)),
        Value::Object(fields) => {
            for (name, value) in fields {
                if matches!(name.as_str(), "id" | "testID" | "nativeID")
                    && let Some(id) = value.as_str()
                {
                    shown.controls.insert(id.to_owned());
                } else {
                    note_shown(value, shown);
                }
            }
        }
        _ => {}
    }
}

fn screens() -> Result<Screens, String> {
    let state = repo::scratch()?;
    let mut phone = start_phone(&state.0, &Look::default(), &[])?;
    let mut screens = Screens::new();

    for screen in astral_phone::SCREENS {
        phone.visit(screen.route);

        if let Some(tree) = phone.phone().tree() {
            let mut shown = Shown::default();
            note_shown(&tree, &mut shown);
            screens.insert(screen.route.to_owned(), shown);
        }
    }

    Ok(screens)
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Matched {
    ios: Release,
}

fn matched() -> Result<Matched, String> {
    let text = std::fs::read_to_string(BUILD).map_err(|error| format!("{BUILD}: {error}"))?;

    toml::from_str(&text).map_err(|error| format!("{BUILD}: {error}"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archived {
    pub id: String,
    pub platform: String,
    pub version: String,
    pub palette: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Archive {
    builds: Vec<Archived>,
}

pub fn archived_from(source: &str) -> Option<Archived> {
    let described = source.strip_prefix("Discord ")?;
    let version = described.split_whitespace().next()?.to_owned();
    let platform = if described.contains("Android") {
        "android"
    } else if described.contains("iOS") {
        "ios"
    } else {
        return None;
    };
    let id = format!("{platform}-{version}");

    Some(Archived {
        palette: format!("{id}.toml"),
        id,
        platform: platform.to_owned(),
        version,
    })
}

fn palette_source(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|line| line.strip_prefix("source = \""))
        .and_then(|rest| rest.strip_suffix('"'))
}

fn version_parts(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

pub fn merged_index(mut index: Vec<Archived>, added: Archived) -> Vec<Archived> {
    index.retain(|known| known.id != added.id);
    index.push(added);
    index.sort_by(|left, right| {
        left.platform
            .cmp(&right.platform)
            .then_with(|| version_parts(&right.version).cmp(&version_parts(&left.version)))
    });
    index
}

fn archive() -> Result<(), String> {
    let folder = Path::new(ARCHIVE);
    std::fs::create_dir_all(folder).map_err(|error| format!("{ARCHIVE}: {error}"))?;
    let mut index = std::fs::read_to_string(ARCHIVE_INDEX)
        .ok()
        .and_then(|text| toml::from_str::<Archive>(&text).ok())
        .unwrap_or_default()
        .builds;

    for palette in PALETTES {
        let text =
            std::fs::read_to_string(palette).map_err(|error| format!("{palette}: {error}"))?;
        let Some(entry) = palette_source(&text).and_then(archived_from) else {
            return Err(format!("{palette}: no Discord source line names the build"));
        };
        std::fs::write(folder.join(&entry.palette), &text)
            .map_err(|error| format!("{ARCHIVE}/{}: {error}", entry.palette))?;
        println!("{ARCHIVE}/{}", entry.palette);
        index = merged_index(index, entry);
    }

    let text = toml::to_string(&Archive { builds: index }).map_err(|error| error.to_string())?;
    std::fs::write(ARCHIVE_INDEX, text).map_err(|error| format!("{ARCHIVE_INDEX}: {error}"))
}

fn update(ipa: &str, release: Release) -> Result<(), String> {
    let matched = Matched { ios: release };
    let text = toml::to_string(&matched).map_err(|error| error.to_string())?;
    std::fs::write(BUILD, text).map_err(|error| format!("{BUILD}: {error}"))?;
    parity::write_controls(&phoenix_palette::binary(Path::new(ipa))?)?;
    discord_strings::run(&["--ipa".into(), ipa.into()])?;
    phoenix_palette::run(&[
        "--ipa".into(),
        ipa.into(),
        "--origin".into(),
        format!("Discord {} for iOS", matched.ios.version),
    ])?;
    archive()
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.first().map(String::as_str) == Some("archive") {
        return archive();
    }

    let flags = Flags::new("discord-build")
        .string("ipa", "")
        .string("report", "")
        .boolean("update")
        .parse(arguments)?;
    let ipa = flags.get("ipa");

    if ipa.is_empty() {
        return Err(
            "usage: astral discord-build --ipa <Discord.ipa> [--report <report.md>] [--update] | archive"
                .into(),
        );
    }

    let (version, build) = astral_tools_build::compat::release_of(Path::new(&ipa))?;
    let release = Release { version, build };
    let before = matched()?.ios;
    let differences = compare(&recorded()?, &shipped(Path::new(&ipa))?);
    let text = report(&before, &release, &differences, &screens()?);
    let output = flags.get("report");

    if output.is_empty() {
        print!("{text}");
    } else {
        std::fs::write(&output, &text).map_err(|error| format!("{output}: {error}"))?;
    }

    if flags.flag("update") {
        update(&ipa, release)?;
    }

    Ok(())
}
