use serde_json::Value;

use crate::crash::Crash;
use crate::fixes::release;
use crate::report::clipped;

const MARK: &str = "<!-- astral-crash:";
const FENCE: &str = "```";
const SIGNATURE_FRAMES: usize = 8;
const LONGEST_TITLE: usize = 240;
const ID_LENGTHS: std::ops::RangeInclusive<usize> = 17..=20;
const INVISIBLE: char = '\u{200b}';

/// Hides Discord IDs: numbers of 17 to 20 digits that are neither an address nor a fraction.
pub fn mask_ids(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;

    while at < text.len() {
        let digits = bytes[at..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();

        if digits == 0 {
            let next = text[at..]
                .find(|letter: char| letter.is_ascii_digit())
                .map_or(text.len(), |found| at + found);
            out.push_str(&text[at..next]);
            at = next;
            continue;
        }

        let before = &bytes[..at];
        let in_number = before.ends_with(b".") && at >= 2 && before[at - 2].is_ascii_digit();

        if ID_LENGTHS.contains(&digits) && !before.ends_with(b"0x") && !in_number {
            out.push_str("[id]");
        } else {
            out.push_str(&text[at..at + digits]);
        }

        at += digits;
    }

    out
}

/// Text from a phone, so that it can neither call on someone nor leave its line or cell.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = ' ';

    for letter in mask_ids(text).chars() {
        match letter {
            '\n' | '\r' => out.push(' '),
            '|' => out.push_str("\\|"),
            '<' => out.push_str("&lt;"),
            '@' | '#' if !last.is_alphanumeric() => {
                out.push(letter);
                out.push(INVISIBLE);
            }
            _ => out.push(letter),
        }

        last = letter;
    }

    out
}

fn code(text: &str) -> String {
    mask_ids(text).replace(['`', '\n', '\r'], " ")
}

struct Frame<'a> {
    binary: &'a str,
    offset: &'a str,
    uuid: &'a str,
}

fn hexadecimal(text: &str) -> bool {
    text.strip_prefix("0x").is_some_and(|digits| {
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// Reads `#3 0x1f00 Discord + 0x7200 UUID FF27…`.
fn frame(line: &str) -> Option<Frame<'_>> {
    let (number, rest) = line.strip_prefix('#')?.split_once(' ')?;
    let (address, rest) = rest.split_once(' ')?;
    let (binary, place) = rest.rsplit_once(" + ")?;
    let (offset, uuid) = place.split_once(" UUID ").unwrap_or((place, ""));
    let numbered = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());

    (numbered && hexadecimal(address) && hexadecimal(offset) && !uuid.contains(' ')).then_some(
        Frame {
            binary,
            offset,
            uuid,
        },
    )
}

fn in_system_library(frame: &Frame) -> bool {
    frame.binary.starts_with("lib") && frame.binary.ends_with(".dylib")
}

/// What stays the same each time one crash happens, as `crates/diagnostics/src/metrickit.rs` has it.
pub fn signature(kind: &str, detail: &str) -> Option<String> {
    let frames: Vec<Frame> = detail.lines().filter_map(frame).collect();
    let any_own = frames.iter().any(|frame| !in_system_library(frame));
    let shown: Vec<String> = frames
        .iter()
        .filter(|frame| !any_own || !in_system_library(frame))
        .take(SIGNATURE_FRAMES)
        .map(|frame| format!("{} {} {}", frame.binary, frame.offset, frame.uuid))
        .collect();
    let signal = detail
        .lines()
        .find(|line| line.starts_with("Signal "))
        .unwrap_or_default();

    (!shown.is_empty()).then(|| format!("{kind}\n{signal}\n{}", shown.join("\n")))
}

/// The crash an issue or comment was written for.
pub fn marked(body: &str) -> Option<&str> {
    let (fingerprint, _) = body.strip_prefix(MARK)?.split_once(' ')?;

    crate::report::valid_fingerprint(fingerprint).then_some(fingerprint)
}

/// The part before the crash's own text, which only astral writes.
pub fn head(body: &str) -> &str {
    body.split(FENCE).next().unwrap_or_default()
}

pub fn issue_signature(body: &str) -> Option<String> {
    let mut parts = body.split(FENCE);
    let (_, kind) = parts.next()?.split_once("**")?;
    let (kind, _) = kind.split_once("**")?;

    signature(kind, parts.next()?)
}

pub fn title(crash: &Crash) -> String {
    let title = clipped(crash.report.get("title"), LONGEST_TITLE);

    format!("crash: {}", plain(&title))
        .chars()
        .take(LONGEST_TITLE)
        .collect()
}

fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => plain(text),
        Value::Array(items) => plain(
            &items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
        ),
        other => other.to_string(),
    }
}

pub fn body(fingerprint: &str, crash: &Crash) -> String {
    let report = &crash.report;
    let text = |name: &str| report[name].as_str().unwrap_or_default();
    let environment = &report["environment"];
    let versions: Vec<String> = crash
        .versions
        .iter()
        .map(|version| plain(version))
        .collect();
    let mut lines = vec![
        format!("{MARK}{fingerprint} -->"),
        format!(
            "**{}** · reported {} time(s) · astral {}",
            text("kind"),
            crash.count,
            versions.join(", ")
        ),
        String::new(),
    ];

    for (label, name) in [
        ("Plugin", "plugin"),
        ("Hook point", "hook"),
        ("Frame", "frame"),
    ] {
        if !text(name).is_empty() {
            lines.push(format!("- {label}: `{}`", code(text(name))));
        }
    }

    if let Some(discord) = environment["discord"]
        .as_str()
        .filter(|name| !name.is_empty())
    {
        let phoenix = environment["phoenix"]
            .as_str()
            .filter(|name| !name.is_empty())
            .map(|name| format!(" · Phoenix {}", plain(name)))
            .unwrap_or_default();
        lines.push(format!("- Discord: {}{phoenix}", plain(discord)));
    }

    lines.push(String::new());
    lines.push(FENCE.to_owned());
    lines.push(mask_ids(text("detail")).replace(FENCE, "'''"));
    lines.push(FENCE.to_owned());
    lines.extend(["", "| | |", "| --- | --- |"].map(str::to_owned));

    for (key, value) in environment.as_object().into_iter().flatten() {
        lines.push(format!("| {} | {} |", plain(key), shown(value)));
    }

    lines.join("\n")
}

/// The newest version that reported a crash, when it is older than the newest release.
pub fn outdated<'a>(versions: &'a [String], current: &str) -> Option<&'a str> {
    let newest = versions.iter().max_by_key(|version| release(version))?;

    (release(newest)? < release(current)?).then_some(newest)
}
