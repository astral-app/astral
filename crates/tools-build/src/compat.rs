use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::flags::Flags;
use crate::ipa_archive::{self as archive, Ipa};
use crate::macho;

const USAGE: &str = "usage: astral compat --ipa <decrypted Discord.ipa> [--channel stable] [--baseline compat.toml] [--results compat.toml] [--report report.md]";
const NO_PHOENIX: &str = "this Discord build ships no Phoenix engine";
const LOAD_UUID: u32 = 0x1b;
const SIGNATURES: &str = include_str!("../compat-signatures.toml");

#[derive(Deserialize)]
pub struct SignatureReview {
    pub verified: u64,
    pub expires: u64,
}

#[derive(Deserialize)]
struct SignatureReviews {
    signatures: BTreeMap<String, SignatureReview>,
}

pub fn signature_reviews() -> BTreeMap<String, SignatureReview> {
    toml::from_str::<SignatureReviews>(SIGNATURES)
        .map(|reviews| reviews.signatures)
        .unwrap_or_default()
}

pub fn serde_table_count(phoenix: &[u8]) -> usize {
    let view = astral_core::diagnostics::locate::AstralImageView {
        image: phoenix.as_ptr(),
        length: phoenix.len(),
        slide: 0,
        file: 1,
    };

    astral_core::diagnostics::locate::serde_tables(&view).len()
}

pub fn expiring_signatures(build: &str, patterns: &BTreeMap<String, usize>) -> Vec<String> {
    let Ok(build) = build.trim().parse::<u64>() else {
        return Vec::new();
    };

    let reviews = signature_reviews();

    patterns
        .keys()
        .filter(|name| {
            reviews
                .get(*name)
                .is_none_or(|review| build >= review.expires)
        })
        .cloned()
        .collect()
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub ops_arrived: u64,
    pub host_call: u64,
    #[serde(default)]
    pub host_vtable: u64,
    pub property_count: i64,
    pub resolved: i64,
    pub missing: Option<String>,
    #[serde(default)]
    pub properties: BTreeMap<String, u16>,
    #[serde(default)]
    pub located_via: BTreeMap<String, String>,
}

pub const OPS_ARRIVED_SEAM: &str = "opsArrived";
pub const HOST_CALL_SEAM: &str = "hostCall";
pub const HOST_VTABLE_SEAM: &str = "hostVtable";

fn located_text(probe: &Probe, seam: &str, offset: u64) -> String {
    match probe.located_via.get(seam) {
        Some(via) if offset != 0 => format!("`0x{offset:x}` via {via}"),
        _ => format!("`0x{offset:x}`"),
    }
}

fn fallback_changes(result: &CompatResult, baseline: &CompatResult) -> Vec<String> {
    [
        ("`opsArrived`", OPS_ARRIVED_SEAM),
        ("Host-call entry", HOST_CALL_SEAM),
        ("Host callbacks vtable", HOST_VTABLE_SEAM),
    ]
    .into_iter()
    .filter_map(|(label, seam)| {
        let before = baseline.probe.located_via.get(seam)?;
        let now = result.probe.located_via.get(seam)?;

        (before != now).then(|| format!("{label} now found via {now} (was {before})"))
    })
    .collect()
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CompatResult {
    pub phoenix: bool,
    pub channel: String,
    pub version: String,
    pub build: String,
    #[serde(rename = "phoenixUUID")]
    pub phoenix_uuid: String,
    pub probe: Probe,
    #[serde(default)]
    pub access_gate: usize,
    #[serde(default)]
    pub patterns: BTreeMap<String, usize>,
    #[serde(default)]
    pub expiring: Vec<String>,
    #[serde(default)]
    pub serde_tables: usize,
    #[serde(default)]
    pub exports: Vec<String>,
    pub supported: bool,
}

pub fn pattern_matches(phoenix: &[u8]) -> BTreeMap<String, usize> {
    use astral_core::diagnostics::locate::{AstralImageView, PATTERNS, pattern_sites_in};

    let view = AstralImageView {
        image: phoenix.as_ptr(),
        length: phoenix.len(),
        slide: 0,
        file: 1,
    };

    PATTERNS
        .iter()
        .map(|pattern| {
            (
                pattern.name.to_owned(),
                pattern_sites_in(&view, pattern).len(),
            )
        })
        .collect()
}

fn pattern_text(count: usize) -> String {
    match count {
        0 => "**no match**".to_owned(),
        1 => "unique".to_owned(),
        count => format!("**{count} matches**"),
    }
}

struct Extracted {
    version: String,
    build: String,
    phoenix: Option<Vec<u8>>,
}

fn extract(ipa_path: &Path) -> Result<Extracted, String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info = ipa.info(&app)?;

    Ok(Extracted {
        version: archive::text(&info, "CFBundleShortVersionString"),
        build: archive::text(&info, "CFBundleVersion"),
        phoenix: ipa
            .read(&format!(
                "{app}Frameworks/PhoenixFatClient.framework/PhoenixFatClient"
            ))
            .ok(),
    })
}

pub fn image_uuid(data: &[u8]) -> Result<String, String> {
    let file = macho::parse(data)?;
    let raw = file
        .loads
        .iter()
        .find(|raw| {
            raw.len() >= 24 && u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) == LOAD_UUID
        })
        .ok_or("PhoenixFatClient has no LC_UUID")?;
    let text: String = raw[8..24]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    Ok(format!(
        "{}-{}-{}-{}-{}",
        &text[0..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..32]
    ))
}

fn read_baseline(path: &str) -> Option<CompatResult> {
    if path.is_empty() {
        return None;
    }

    toml::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn access_gate_text(evaluators: usize) -> String {
    match evaluators {
        0 => "**not found**: the non-tester unlock would not apply".to_owned(),
        count => format!("{count} evaluators patched"),
    }
}

fn missing_from(names: &[String], other: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| other.binary_search(name).is_err())
        .map(|name| format!("`{name}`"))
        .collect()
}

fn export_changes(result: &CompatResult, baseline: &CompatResult) -> Vec<String> {
    if baseline.exports.is_empty() {
        return Vec::new();
    }

    let mut changes = Vec::new();
    let added = missing_from(&result.exports, &baseline.exports);

    if !added.is_empty() {
        changes.push(format!("Phoenix exports added: {}", added.join(", ")));
    }

    let removed = missing_from(&baseline.exports, &result.exports);

    if !removed.is_empty() {
        changes.push(format!("Phoenix exports removed: {}", removed.join(", ")));
    }

    changes
}

fn names(properties: &BTreeMap<String, u16>, other: &BTreeMap<String, u16>) -> Vec<String> {
    properties
        .keys()
        .filter(|name| !other.contains_key(*name))
        .map(|name| format!("`{name}`"))
        .collect()
}

pub fn seam_diff(result: &CompatResult, baseline: &CompatResult) -> String {
    let mut changes = Vec::new();
    let added = names(&result.probe.properties, &baseline.probe.properties);

    if !added.is_empty() {
        changes.push(format!("View properties added: {}", added.join(", ")));
    }

    let removed = names(&baseline.probe.properties, &result.probe.properties);

    if !removed.is_empty() {
        changes.push(format!("View properties removed: {}", removed.join(", ")));
    }

    for (seam, before, now) in [
        (
            "`opsArrived`",
            baseline.probe.ops_arrived != 0,
            result.probe.ops_arrived != 0,
        ),
        (
            "Host-call entry",
            baseline.probe.host_call != 0,
            result.probe.host_call != 0,
        ),
        (
            "Host callbacks vtable",
            baseline.probe.host_vtable != 0,
            result.probe.host_vtable != 0,
        ),
    ] {
        if before != now {
            changes.push(format!(
                "{seam} {}",
                if now { "found again" } else { "is gone" }
            ));
        }
    }

    for (name, count) in &result.patterns {
        let before = baseline.patterns.get(name).copied().unwrap_or(1);

        if before != *count {
            changes.push(format!("Pattern {name} {before} → {count} matches"));
        }
    }

    changes.extend(fallback_changes(result, baseline));
    changes.extend(export_changes(result, baseline));

    if baseline.access_gate != result.access_gate {
        changes.push(format!(
            "Access gate evaluators {} → {}",
            baseline.access_gate, result.access_gate
        ));
    }

    if changes.is_empty() {
        return String::new();
    }

    format!(
        "\nSeams that changed since Discord {} ({}):\n\n- {}\n",
        baseline.version,
        baseline.build,
        changes.join("\n- ")
    )
}

pub fn report(result: &CompatResult, baseline: Option<&CompatResult>) -> String {
    let status = if result.supported {
        "supported"
    } else {
        "**not supported**"
    };

    let missing = result
        .probe
        .missing
        .as_ref()
        .map_or_else(|| "none".to_owned(), |missing| format!("`{missing}`"));
    let mut report = format!(
        "## astral on Discord {} ({}, {})\n\nPhoenix `{}` is {status}.\n\n| Check | Result |\n| --- | --- |\n| `opsArrived` | {} |\n| Host-call entry | {} |\n| Host callbacks vtable | {} |\n| View properties | {} in Phoenix, {} resolved, missing {missing} |\n| Access gate | {} |\n",
        result.version,
        result.build,
        result.channel,
        result.phoenix_uuid,
        located_text(&result.probe, OPS_ARRIVED_SEAM, result.probe.ops_arrived),
        located_text(&result.probe, HOST_CALL_SEAM, result.probe.host_call),
        located_text(&result.probe, HOST_VTABLE_SEAM, result.probe.host_vtable),
        result.probe.property_count,
        result.probe.resolved,
        access_gate_text(result.access_gate),
    );

    for (name, count) in &result.patterns {
        report.push_str(&format!("| Pattern {name} | {} |\n", pattern_text(*count)));
    }

    report.push_str(&format!(
        "| Serde field tables | {} |\n",
        result.serde_tables
    ));

    if !result.expiring.is_empty() {
        let reviews = signature_reviews();
        let lines: Vec<String> = result
            .expiring
            .iter()
            .map(|name| {
                reviews.get(name).map_or_else(
                    || format!("{name}: never reviewed"),
                    |review| {
                        format!(
                            "{name}: verified on build {}, due by build {}",
                            review.verified, review.expires
                        )
                    },
                )
            })
            .collect();
        report.push_str(&format!(
            "\nSignatures due for review on this build. They still match, but check each one against this Phoenix and move its `verified` and `expires` in `crates/tools-build/compat-signatures.toml`:\n\n- {}\n",
            lines.join("\n- ")
        ));
    }

    let Some(baseline) = baseline else {
        return report;
    };

    report.push_str(&seam_diff(result, baseline));
    let changes: Vec<String> = result
        .probe
        .properties
        .iter()
        .filter_map(|(name, id)| {
            baseline
                .probe
                .properties
                .get(name)
                .filter(|before| *before != id)
                .map(|before| format!("`{name}` {before} → {id}"))
        })
        .collect();

    if !changes.is_empty() {
        report.push_str(&format!(
            "\nProperty IDs that moved since Discord {} ({}), resolved at launch:\n\n- {}\n",
            baseline.version,
            baseline.build,
            changes.join("\n- ")
        ));
    } else if baseline.phoenix_uuid != result.phoenix_uuid {
        report.push_str(&format!(
            "\nNo property IDs moved since Discord {} ({}).\n",
            baseline.version, baseline.build
        ));
    }

    report
}

pub fn write_results<T: Serialize>(
    result: &T,
    results: &str,
    report_path: &str,
    report: &str,
) -> Result<(), String> {
    let encoded = toml::to_string_pretty(result).map_err(|error| error.to_string())?;
    std::fs::write(results, encoded)
        .map_err(|error| format!("Failed to write {results}: {error}"))?;

    if !report_path.is_empty() {
        std::fs::write(report_path, report)
            .map_err(|error| format!("Failed to write {report_path}: {error}"))?;
    }

    print!("{report}");

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("compat")
        .string("ipa", "")
        .string("channel", "stable")
        .string("baseline", "")
        .string("results", "compat.toml")
        .string("report", "")
        .parse(arguments)?;
    let ipa = flags.get("ipa");

    if ipa.is_empty() {
        return Err(USAGE.into());
    }

    let extracted = extract(Path::new(&ipa))?;

    let mut result = CompatResult {
        channel: flags.get("channel"),
        version: extracted.version,
        build: extracted.build,
        ..CompatResult::default()
    };

    let Some(phoenix) = extracted.phoenix else {
        let report = format!(
            "## astral on Discord {} ({}, {})\n\nThis build ships no Phoenix engine, so astral has nothing to run on.\n",
            result.version, result.build, result.channel
        );
        write_results(
            &result,
            &flags.get("results"),
            &flags.get("report"),
            &report,
        )?;
        return Err(NO_PHOENIX.into());
    };

    result.phoenix = true;
    result.phoenix_uuid = image_uuid(&phoenix)?;
    result.probe = crate::wire_probe::probe(&phoenix);
    result.access_gate = crate::phoenix::access_gate_evaluators(&phoenix);
    result.patterns = pattern_matches(&phoenix);
    result.expiring = expiring_signatures(&result.build, &result.patterns);
    result.serde_tables = serde_table_count(&phoenix);
    result.exports = macho::exported_symbols(&phoenix);
    result.supported = result.probe.ops_arrived != 0
        && result.probe.host_call != 0
        && result.probe.host_vtable != 0
        && result.probe.missing.is_none()
        && result.access_gate != 0;
    let report = report(&result, read_baseline(&flags.get("baseline")).as_ref());
    write_results(
        &result,
        &flags.get("results"),
        &flags.get("report"),
        &report,
    )?;

    if !result.supported {
        return Err("this Discord build is not supported".into());
    }

    Ok(())
}
