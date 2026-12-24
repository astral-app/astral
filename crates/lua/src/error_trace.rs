use astral_pluto_vm::{HeldTables, Str, Trace, TracedFrame, chunk_id};

const MOST_LINES: usize = 64;
const BYTES_PER_KIB: usize = 1024;
const PERCENT: u64 = 100;

/// Which lines were running each time the instruction budget was counted.
#[derive(Default)]
pub struct HotLines {
    samples: u64,
    lines: Vec<(Str, i32, u64)>,
}

impl HotLines {
    pub fn clear(&mut self) {
        self.samples = 0;
        self.lines.clear();
    }

    pub fn count(&mut self, (source, line): (Str, i32)) {
        self.samples += 1;

        if let Some(known) = self
            .lines
            .iter_mut()
            .find(|known| known.1 == line && known.0 == source)
        {
            known.2 += 1;
        } else if self.lines.len() < MOST_LINES {
            self.lines.push((source, line, 1));
        }
    }

    fn hottest(&self) -> Option<String> {
        let (source, line, count) = self.lines.iter().max_by_key(|(_, _, count)| *count)?;

        Some(format!(
            "hottest line: {}:{line}, running in {}% of samples",
            chunk_id(source),
            count * PERCENT / self.samples
        ))
    }
}

fn frame_line(frame: &TracedFrame) -> String {
    let place = format!("{}:{}", chunk_id(&frame.source), frame.line);

    let function = match &frame.name {
        Some(name) => format!("in {}", String::from_utf8_lossy(name)),
        None if frame.line_defined == 0 => "in the main chunk".to_owned(),
        None => format!("in the function at line {}", frame.line_defined),
    };

    let locals = frame
        .locals
        .iter()
        .map(|local| format!("{} {}", String::from_utf8_lossy(&local.name), local.kind))
        .collect::<Vec<_>>();

    if locals.is_empty() {
        return format!("  {place} {function}");
    }

    format!("  {place} {function} ({})", locals.join(", "))
}

fn counted(count: usize, one: &str, more: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { more })
}

fn table_line(tables: &HeldTables) -> String {
    format!(
        "  {} holds {} in {}, {} KB",
        tables.name,
        counted(tables.entries, "entry", "entries"),
        counted(tables.count, "table", "tables"),
        tables.bytes.div_ceil(BYTES_PER_KIB)
    )
}

/// The calls that led to an error, with the names and types of variables but never a value.
pub fn describe(trace: &Trace, hot: Option<&HotLines>) -> String {
    let mut lines = vec!["calls, innermost first:".to_owned()];
    lines.extend(trace.frames.iter().map(frame_line));

    if trace.left_out > 0 {
        lines.push(format!("  and {} more", trace.left_out));
    }

    if !trace.largest_tables.is_empty() {
        lines.push("largest tables:".to_owned());
        lines.extend(trace.largest_tables.iter().map(table_line));
    }

    lines.extend(hot.and_then(HotLines::hottest));

    lines.join("\n")
}
