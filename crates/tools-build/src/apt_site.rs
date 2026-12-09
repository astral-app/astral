use std::collections::BTreeMap;
use std::path::Path;

pub const DEFAULT_BASE: &str = "https://astral.llc/repo/";
const DEPICTIONS: &str = "depictions";
const REPO_NAME: &str = "astral";
const REPO_DESCRIPTION: &str = "The APT repository for astral, a native client mod for Discord with Lua plugins. Add it to your package manager to install and update astral on a jailbroken device.";

const STYLE: &str = ":root { color-scheme: light dark; --accent: #8b7cf6; }
body { margin: 0; font: 16px/1.5 system-ui, sans-serif; background: Canvas; color: CanvasText; }
main { max-width: 44rem; margin: 0 auto; padding: 2rem; }
header { text-align: center; }
header img { width: 96px; height: 96px; border-radius: 22px; }
h1 { margin: 1rem 0 0.25rem; font-size: 2rem; }
h2 { margin: 2rem 0 0.75rem; font-size: 1.15rem; }
p { margin: 0 0 1rem; }
.muted { opacity: 0.75; }
.managers { display: grid; grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr)); gap: 0.5rem; margin: 1.5rem 0; }
.card, .managers a, .downloads a { display: block; padding: 0.75rem 1rem; border-radius: 12px; border: 1px solid color-mix(in srgb, CanvasText 15%, transparent); color: inherit; text-decoration: none; }
.managers a { text-align: center; font-weight: 600; }
a.card:hover, .managers a:hover, .downloads a:hover { border-color: var(--accent); }
.card h3 { margin: 0 0 0.25rem; font-size: 1.05rem; }
.cards, .downloads { display: grid; gap: 0.5rem; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.35rem 1rem; margin: 1rem 0; }
dt { opacity: 0.7; }
dd { margin: 0; }
code { font-size: 0.85em; }";

pub type Stanza = BTreeMap<String, String>;

pub fn parse_packages(text: &str) -> Vec<Stanza> {
    text.split("\n\n")
        .map(|block| {
            block
                .lines()
                .filter_map(|line| line.split_once(": "))
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect::<Stanza>()
        })
        .filter(|stanza| stanza.contains_key("Package"))
        .collect()
}

pub fn depiction_url(base: &str, package: &str) -> String {
    format!("{base}{DEPICTIONS}/{package}.html")
}

pub fn with_depiction(control: &str, base: &str) -> String {
    if control.lines().any(|line| line.starts_with("Depiction:")) {
        return control.to_owned();
    }

    let package = control
        .lines()
        .find_map(|line| line.strip_prefix("Package: "))
        .unwrap_or_default();

    if package.is_empty() {
        return control.to_owned();
    }

    format!("{control}\nDepiction: {}", depiction_url(base, package))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn field<'a>(stanza: &'a Stanza, key: &str) -> &'a str {
    stanza.get(key).map_or("", String::as_str)
}

fn display_name(stanza: &Stanza) -> &str {
    stanza
        .get("Name")
        .map_or_else(|| field(stanza, "Package"), String::as_str)
}

fn document(title: &str, description: &str, icon: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n<meta name=\"description\" content=\"{}\">\n<link rel=\"icon\" href=\"{icon}\">\n<style>\n{STYLE}\n</style>\n</head>\n<body>\n<main>\n{body}\n</main>\n</body>\n</html>\n",
        escape(title),
        escape(description)
    )
}

pub fn manager_links(base: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Sileo", format!("sileo://source/{base}")),
        ("Zebra", format!("zbra://sources/add/{base}")),
        ("Saily", format!("apt-repo://{base}")),
        (
            "Cydia",
            format!("cydia://url/https://cydia.saurik.com/api/share#?source={base}"),
        ),
    ]
}

pub fn grouped(stanzas: &[Stanza]) -> BTreeMap<String, Vec<&Stanza>> {
    let mut groups: BTreeMap<String, Vec<&Stanza>> = BTreeMap::new();

    for stanza in stanzas {
        groups
            .entry(field(stanza, "Package").to_owned())
            .or_default()
            .push(stanza);
    }

    groups
}

pub fn landing(base: &str, stanzas: &[Stanza]) -> String {
    let managers: String = manager_links(base)
        .into_iter()
        .map(|(name, url)| format!("<a href=\"{}\">Add to {name}</a>\n", escape(&url)))
        .collect();
    let cards: String = grouped(stanzas)
        .iter()
        .filter_map(|(package, versions)| {
            let newest = versions.first()?;
            Some(format!(
                "<a class=\"card\" href=\"{DEPICTIONS}/{}.html\"><h3>{}</h3><p class=\"muted\">{}</p><p class=\"muted\"><code>{}</code> · {}</p></a>\n",
                escape(package),
                escape(display_name(newest)),
                escape(field(newest, "Description")),
                escape(package),
                escape(field(newest, "Version"))
            ))
        })
        .collect();
    let body = format!(
        "<header>\n<img src=\"CydiaIcon.png\" alt=\"\">\n<h1>{REPO_NAME}</h1>\n<p class=\"muted\">{REPO_DESCRIPTION}</p>\n</header>\n<div class=\"managers\">\n{managers}</div>\n<p class=\"muted\">Or add <code>{}</code> as a source by hand.</p>\n<h2>Packages</h2>\n<div class=\"cards\">\n{cards}</div>",
        escape(base)
    );

    document(
        &format!("{REPO_NAME} APT repository"),
        REPO_DESCRIPTION,
        "CydiaIcon.png",
        &body,
    )
}

fn size_text(bytes: &str) -> String {
    bytes
        .parse::<f64>()
        .map(|size| format!("{:.1} MB", size / 1_000_000.0))
        .unwrap_or_default()
}

pub fn depiction(base: &str, versions: &[&Stanza]) -> String {
    let Some(newest) = versions.first() else {
        return String::new();
    };

    let details: String = [
        ("Version", field(newest, "Version").to_owned()),
        ("Package", field(newest, "Package").to_owned()),
        ("Author", field(newest, "Author").to_owned()),
        ("Section", field(newest, "Section").to_owned()),
        ("Depends", field(newest, "Depends").to_owned()),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(label, value)| format!("<dt>{label}</dt><dd>{}</dd>", escape(&value)))
    .collect();
    let downloads: String = versions
        .iter()
        .map(|stanza| {
            format!(
                "<a href=\"{}{}\">{} {} for <code>{}</code> · {}</a>\n",
                escape(base),
                escape(field(stanza, "Filename")),
                escape(display_name(stanza)),
                escape(field(stanza, "Version")),
                escape(field(stanza, "Architecture")),
                size_text(field(stanza, "Size"))
            )
        })
        .collect();
    let body = format!(
        "<header>\n<img src=\"../CydiaIcon.png\" alt=\"\">\n<h1>{}</h1>\n<p class=\"muted\">{}</p>\n</header>\n<dl>{details}</dl>\n<h2>Downloads</h2>\n<div class=\"downloads\">\n{downloads}</div>\n<p class=\"muted\"><a href=\"../\">{REPO_NAME} APT repository</a></p>",
        escape(display_name(newest)),
        escape(field(newest, "Description"))
    );

    document(
        display_name(newest),
        field(newest, "Description"),
        "../CydiaIcon.png",
        &body,
    )
}

fn write(path: &Path, contents: &str) -> Result<(), String> {
    std::fs::write(path, contents)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

pub fn write_site(root: &Path, base: &str, packages: &str) -> Result<(), String> {
    let stanzas = parse_packages(packages);
    write(&root.join("index.html"), &landing(base, &stanzas))?;
    let directory = root.join(DEPICTIONS);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Failed to create {}: {error}", directory.display()))?;

    for (package, versions) in grouped(&stanzas) {
        write(
            &directory.join(format!("{package}.html")),
            &depiction(base, &versions),
        )?;
    }

    Ok(())
}
