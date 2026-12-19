use sha2::{Digest, Sha256};

use crate::repo;

pub const LOG: [&str; 3] = ["packages", "catalog", "transparency.log"];
const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const ASTRAL_SECTION: &str = "[astral]";
const SEQUENCE_KEY: &str = "sequence";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub sequence: u64,
    pub digest: String,
    pub chain: String,
}

fn sha256_hex(bytes: &[u8]) -> String {
    crate::hex::lower(&Sha256::digest(bytes))
}

pub fn chained(previous: &str, digest: &str) -> String {
    sha256_hex(format!("{previous}{digest}").as_bytes())
}

fn parse_entry(line: &str) -> Option<Entry> {
    let mut parts = line.split_whitespace();
    let entry = Entry {
        sequence: parts.next()?.parse().ok()?,
        digest: parts.next()?.to_owned(),
        chain: parts.next()?.to_owned(),
    };

    parts.next().is_none().then_some(entry)
}

pub fn entries(log: &str) -> Result<Vec<Entry>, String> {
    log.lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(index, line)| {
            parse_entry(line)
                .ok_or_else(|| format!("{}: line {} is malformed", LOG.join("/"), index + 1))
        })
        .collect()
}

pub fn verify_chain(entries: &[Entry]) -> Result<(), String> {
    let mut previous = GENESIS.to_owned();

    for (index, entry) in entries.iter().enumerate() {
        if entry.sequence != index as u64 + 1 {
            return Err(format!(
                "transparency log entry {} has sequence {}",
                index + 1,
                entry.sequence
            ));
        }

        if entry.chain != chained(&previous, &entry.digest) {
            return Err(format!(
                "transparency log entry {} breaks the hash chain",
                entry.sequence
            ));
        }

        previous.clone_from(&entry.chain);
    }

    Ok(())
}

fn is_sequence_line(line: &str) -> bool {
    line.split('=').next().map(str::trim) == Some(SEQUENCE_KEY)
}

pub fn with_sequence(index: &str, sequence: u64) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut in_astral = false;
    let mut last_in_astral = None;

    for line in index.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with('[') {
            in_astral = trimmed == ASTRAL_SECTION;
        } else if in_astral && is_sequence_line(trimmed) {
            continue;
        }

        lines.push(line.to_owned());

        if in_astral && !trimmed.is_empty() {
            last_in_astral = Some(lines.len());
        }
    }

    let line = format!("{SEQUENCE_KEY} = {sequence}");

    match last_in_astral {
        Some(after) => lines.insert(after, line),
        None => {
            lines.insert(0, line);
            lines.insert(0, ASTRAL_SECTION.to_owned());
        }
    }

    let mut text = lines.join("\n");

    if index.ends_with('\n') {
        text.push('\n');
    }

    text
}

pub fn next(index: &str, log: &[Entry]) -> (String, Option<Entry>) {
    let (sequence, previous) = log
        .last()
        .map_or((0, GENESIS), |last| (last.sequence, last.chain.as_str()));

    if let Some(last) = log.last() {
        let unchanged = with_sequence(index, last.sequence);

        if sha256_hex(unchanged.as_bytes()) == last.digest {
            return (unchanged, None);
        }
    }

    let sequence = sequence + 1;
    let stamped = with_sequence(index, sequence);
    let digest = sha256_hex(stamped.as_bytes());
    let chain = chained(previous, &digest);

    (
        stamped,
        Some(Entry {
            sequence,
            digest,
            chain,
        }),
    )
}

pub fn record() -> Result<(), String> {
    let index_path = repo::path(&[repo::CATALOG]);
    let log_path = repo::path(&LOG);
    let index = repo::read(&index_path)?;
    let log = std::fs::read_to_string(&log_path).unwrap_or_default();
    let existing = entries(&log)?;
    verify_chain(&existing)?;
    let (stamped, appended) = next(&index, &existing);

    if stamped != index {
        std::fs::write(&index_path, &stamped)
            .map_err(|error| format!("{}: {error}", index_path.display()))?;
    }

    let Some(entry) = appended else {
        return Ok(());
    };

    let mut log = log;
    log.push_str(&format!(
        "{} {} {}\n",
        entry.sequence, entry.digest, entry.chain
    ));
    std::fs::write(&log_path, log).map_err(|error| format!("{}: {error}", log_path.display()))
}

pub fn verify_current() -> Result<(), String> {
    let index = repo::read(&repo::path(&[repo::CATALOG]))?;
    let log = entries(&std::fs::read_to_string(repo::path(&LOG)).unwrap_or_default())?;
    verify_chain(&log)?;
    let last = log
        .last()
        .ok_or("the transparency log is empty (run astral sign)")?;

    if sha256_hex(index.as_bytes()) == last.digest {
        Ok(())
    } else {
        Err("the catalog is not the last entry in its transparency log (run astral sign)".into())
    }
}
