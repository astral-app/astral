use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::{Value, json};

const SITE_NAME: &str = "astral";
const DEFAULT_BASE: &str = "https://astral.llc";
const ICON_PATH: &str = "/icon.png";
pub const FAVICON_PATH: &str = "/favicon.svg";
const THEME_COLOR: &str = "#8B7CF6";
const ACCENT_COLOR: u32 = 0x8B_7C_F6;

const FALLBACK_DESCRIPTION: &str =
    "A native client mod for Discord on iOS and Android, with Lua plugins.";

const MAX_DESCRIPTION: usize = 200;
const CONTAINER: u8 = 17;
const SECTION: u8 = 9;
const TEXT_DISPLAY: u8 = 10;
const THUMBNAIL: u8 = 11;
const SEPARATOR: u8 = 14;
const SMALL_SPACING: u8 = 1;
const ACTION_ROW: u8 = 1;
const BUTTON: u8 = 2;
const LINK_STYLE: u8 = 5;
const MARKDOWN_SPECIALS: &str = "\\`*_{}[]()<>#+-.!|~";

pub struct PageMeta {
    pub title: String,
    pub description: String,
    pub url: String,
    pub image: String,
}

fn first_capture(pattern: &str, html: &str) -> Option<String> {
    let regex = Regex::new(pattern).ok()?;
    let text = regex.captures(html)?.get(1)?.as_str();
    let cleaned = collapse(&strip_tags(text));

    (!cleaned.is_empty()).then_some(cleaned)
}

fn strip_tags(text: &str) -> String {
    Regex::new(r"(?s)<[^>]*>")
        .map(|tags| tags.replace_all(text, "").into_owned())
        .unwrap_or_else(|_| text.to_owned())
}

fn collapse(text: &str) -> String {
    let decoded = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");

    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= MAX_DESCRIPTION {
        return text.to_owned();
    }

    let cut: String = text.chars().take(MAX_DESCRIPTION - 1).collect();

    format!("{}…", cut.trim_end())
}

fn escape_attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn escape_markdown(text: &str) -> String {
    text.chars()
        .flat_map(|character| {
            let escaped = MARKDOWN_SPECIALS.contains(character).then_some('\\');
            escaped.into_iter().chain(std::iter::once(character))
        })
        .collect()
}

pub fn read_meta(html: &str, url: &str, base: &str) -> PageMeta {
    let title =
        first_capture(r"(?is)<title>(.*?)</title>", html).unwrap_or_else(|| SITE_NAME.to_owned());
    let description = first_capture(
        r#"(?is)<meta\s+name="description"\s+content="([^"]*)""#,
        html,
    )
    .or_else(|| first_capture(r"(?is)<main[^>]*>.*?<p[^>]*>(.*?)</p>", html))
    .or_else(|| first_capture(r"(?is)<p[^>]*>(.*?)</p>", html))
    .unwrap_or_else(|| FALLBACK_DESCRIPTION.to_owned());

    PageMeta {
        title,
        description: shorten(&description),
        url: url.to_owned(),
        image: format!("{base}{ICON_PATH}"),
    }
}

fn text(content: &str) -> Value {
    json!({ "type": TEXT_DISPLAY, "content": content })
}

pub fn component_embed(meta: &PageMeta) -> Value {
    let header = json!({
        "type": SECTION,
        "components": [
            text(&format!("-# {SITE_NAME}")),
            text(&format!("**{}**", escape_markdown(&meta.title))),
            text(&escape_markdown(&meta.description)),
        ],
        "accessory": { "type": THUMBNAIL, "media": { "url": meta.image } },
    });

    json!({
        "component": {
            "type": CONTAINER,
            "accent_color": ACCENT_COLOR,
            "components": [
                header,
                { "type": SEPARATOR, "spacing": SMALL_SPACING },
                {
                    "type": ACTION_ROW,
                    "components": [{ "type": BUTTON, "style": LINK_STYLE, "label": "Open", "url": meta.url }],
                },
            ],
        }
    })
}

pub fn tags(meta: &PageMeta) -> String {
    let title = escape_attribute(&meta.title);
    let description = escape_attribute(&meta.description);
    let url = escape_attribute(&meta.url);
    let image = escape_attribute(&meta.image);
    let embed = component_embed(meta).to_string().replace('<', "\\u003c");

    [
        format!("<meta property=\"og:site_name\" content=\"{SITE_NAME}\">"),
        "<meta property=\"og:type\" content=\"website\">".to_owned(),
        format!("<meta property=\"og:title\" content=\"{title}\">"),
        format!("<meta property=\"og:description\" content=\"{description}\">"),
        format!("<meta property=\"og:url\" content=\"{url}\">"),
        format!("<meta property=\"og:image\" content=\"{image}\">"),
        format!("<meta name=\"theme-color\" content=\"{THEME_COLOR}\">"),
        "<meta name=\"twitter:card\" content=\"summary\">".to_owned(),
        format!("<meta name=\"twitter:title\" content=\"{title}\">"),
        format!("<meta name=\"twitter:description\" content=\"{description}\">"),
        format!(
            "<script id=\"discord:component-embed\" type=\"application/json\">{embed}</script>"
        ),
    ]
    .join("\n")
}

pub fn annotate(html: &str, url: &str, base: &str) -> Option<String> {
    if html.contains("og:title") {
        return None;
    }

    let close = html.to_ascii_lowercase().find("</head>")?;
    let meta = read_meta(html, url, base);

    Some(format!(
        "{}{}\n{}",
        &html[..close],
        tags(&meta),
        &html[close..]
    ))
}

pub fn favicon_links() -> String {
    format!(
        "<link rel=\"icon\" type=\"image/svg+xml\" href=\"{FAVICON_PATH}\">\n<link rel=\"apple-touch-icon\" href=\"{ICON_PATH}\">"
    )
}

pub fn with_favicon(html: &str) -> Option<String> {
    let close = html.to_ascii_lowercase().find("</head>")?;
    let icon_links = Regex::new(
        r#"(?i)[ \t]*<link\b[^>]*\brel=["'](?:shortcut )?(?:icon|apple-touch-icon)["'][^>]*>\n?"#,
    )
    .ok()?;
    let head = icon_links.replace_all(&html[..close], "");
    let updated = format!("{head}{}\n{}", favicon_links(), &html[close..]);

    (updated != html).then_some(updated)
}

pub fn page_url(base: &str, relative: &Path) -> String {
    let path = relative.to_string_lossy().replace('\\', "/");
    let trimmed = path.strip_suffix("index.html").unwrap_or(&path);

    format!("{}/{trimmed}", base.trim_end_matches('/'))
}

fn html_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    astral_tools_support::files::walk(root, &|_| false, &mut |path| {
        if path
            .extension()
            .is_some_and(|extension| extension == "html")
        {
            files.push(path.to_path_buf());
        }
    });
    files.sort();

    files
}

pub fn annotate_site(root: &Path, base: &str) -> Result<usize, String> {
    let mut count = 0;

    for file in html_files(root) {
        let html = std::fs::read_to_string(&file)
            .map_err(|error| format!("Failed to read {}: {error}", file.display()))?;
        let relative = file.strip_prefix(root).unwrap_or(&file);
        let iconed = with_favicon(&html);
        let current = iconed.as_deref().unwrap_or(&html);
        let annotated = annotate(current, &page_url(base, relative), base);

        let Some(updated) = annotated.or(iconed) else {
            continue;
        };

        std::fs::write(&file, updated)
            .map_err(|error| format!("Failed to write {}: {error}", file.display()))?;
        count += 1;
    }

    Ok(count)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = astral_tools_support::flags::Flags::new("site-meta")
        .string("base", DEFAULT_BASE)
        .parse(arguments)?;

    let [root] = flags.rest.as_slice() else {
        return Err("usage: astral site-meta [--base <url>] <site directory>".into());
    };

    let count = annotate_site(Path::new(root), &flags.get("base"))?;
    println!("added link previews to {count} pages");

    Ok(())
}
