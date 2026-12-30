use std::collections::BTreeMap;
use std::path::PathBuf;

use astral_core::lua::host as lua_host;
use astral_core::wire::capture::{CapturedScreen, decode};
use astral_core::wire::children::{discord_children, node_record};
use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};
use astral_core::wire::insert::resolved_from;
use astral_core::wire::relative::{Elements, find, is_step};

use crate::support;

const NEAREST_TEXT_ROW: &[u8] = b"Nttext\x1d^";
const NAME_ROW: &[u8] = b"Atimage\x1fttext\x1d";
const DIVIDER: &[u8] = b"Ftview\x1d";
const MESSAGES: &str = "navigation.messages";
const MEMBER: &str = "channel.details.member:";
const CHANNEL: &str = "navigation.channel:";

fn screens() -> Vec<(String, CapturedScreen)> {
    let folder = support::repository().join("apps/web/public/screens");
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .expect("screens")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .collect();
    files.sort();

    files
        .into_iter()
        .map(|path| {
            let screen = decode(&std::fs::read(&path).expect("screen")).expect("screen decodes");
            let name = path
                .file_stem()
                .expect("name")
                .to_string_lossy()
                .into_owned();
            (name, screen)
        })
        .collect()
}

fn drawn(batch: &[u8]) -> Vec<Span> {
    let mut buffer = astral_core::wire::out::AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = spans.len();

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            batch.as_ptr(),
            batch.len(),
            &raw mut buffer,
        );
        astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer);
        wire_scan(
            batch.as_ptr(),
            batch.len(),
            spans.as_mut_ptr(),
            &raw mut count,
        );
    }

    spans.truncate(count);

    spans
}

fn each_named_element(mut seen: impl FnMut(&str, i32, &str, Elements)) {
    for (name, screen) in screens() {
        astral_core::wire::properties::resolve_names(&screen.properties);

        for batch in &screen.batches {
            let spans = drawn(batch);

            let elements = Elements {
                bytes: batch.as_ptr(),
                spans: &spans,
            };

            for node in spans.iter().map(|span| span.id) {
                if let Some(record) =
                    node_record(node).filter(|record| !record.identifier.is_empty())
                {
                    seen(&name, node, &record.identifier, elements);
                }
            }
        }
    }
}

fn holds_text(node: i32) -> bool {
    discord_children(node)
        .into_iter()
        .any(|child| node_record(child).is_some_and(|record| record.kind == "text"))
}

/// The picture an element is looked up by, which a recording may not show.
fn described_picture(path: &str) -> Option<&str> {
    let conditions = path.split_once('\u{1d}')?.0.get(1..)?;

    conditions
        .split(['\u{1c}', '\u{1f}'])
        .find_map(|field| field.strip_prefix('s'))
}

fn screens_showing(picture: &str) -> Vec<String> {
    screens()
        .into_iter()
        .filter(|(_, screen)| {
            screen.batches.iter().any(|batch| {
                batch
                    .windows(picture.len())
                    .any(|bytes| bytes == picture.as_bytes())
            })
        })
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn relative_descriptions_find_the_same_row_in_every_recorded_layout() {
    let (mut members, mut channels, mut dividers) = (0, 0, 0);

    each_named_element(|screen, node, identifier, elements| {
        if identifier.starts_with(MEMBER) {
            members += 1;
            let row = resolved_from(node, NEAREST_TEXT_ROW);
            assert!(holds_text(row), "{screen}: {identifier}");
            assert_eq!(find(elements, node, NEAREST_TEXT_ROW, &mut Vec::new()), row);
        } else if identifier.starts_with(CHANNEL) {
            channels += 1;
            assert!(resolved_from(node, NAME_ROW) > 0, "{screen}: {identifier}");
        } else if identifier == MESSAGES {
            dividers += 1;
            let divider = node_record(resolved_from(node, DIVIDER)).expect("divider");
            assert!(divider.identifier.is_empty() && divider.label.is_empty());
        }
    });

    assert!(members > 0 && channels > 0 && dividers > 0);
}

#[test]
fn addons_find_their_elements_in_the_recorded_screens() {
    let work = support::work("addon-targets");
    let addons = support::repository().join("packages/addons/plugins");
    std::os::unix::fs::symlink(addons, work.join("plugins")).expect("addons");
    support::start_host(&work, support::developer_settings(&work), None);
    let selectors: Vec<(String, String, String)> = lua_host::node_selectors()
        .into_iter()
        .filter(|(_, _, path)| {
            path.bytes()
                .next()
                .is_some_and(|first| is_step(first) || path.contains('\u{1d}'))
        })
        .collect();
    support::stop_host();
    assert!(!selectors.is_empty());
    let mut found: BTreeMap<&(String, String, String), usize> = BTreeMap::new();
    let pictured: BTreeMap<&str, Vec<String>> = selectors
        .iter()
        .filter_map(|(_, _, path)| described_picture(path))
        .map(|picture| (picture, screens_showing(picture)))
        .collect();

    each_named_element(|screen, node, identifier, _| {
        for selector in &selectors {
            let is_shown = described_picture(&selector.2)
                .is_none_or(|picture| pictured[picture].iter().any(|name| name == screen));

            if is_shown && identifier.starts_with(&selector.1) {
                *found.entry(selector).or_default() +=
                    usize::from(resolved_from(node, selector.2.as_bytes()) > 0);
            }
        }
    });

    let mut reached: BTreeMap<(&str, &str), usize> = BTreeMap::new();

    for ((addon, anchor, _), resolved) in &found {
        *reached.entry((addon, anchor)).or_default() += resolved;
    }

    let lost: Vec<_> = reached
        .iter()
        .filter(|(_, reached)| **reached == 0)
        .collect();
    assert!(lost.is_empty(), "{lost:#?}");
}
