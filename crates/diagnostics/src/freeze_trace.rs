use std::fmt::Write;

const ROOM_FOR_MAIN: usize = 2;
const PRESSURE: &str = "/proc/pressure/cpu -----";
const MAIN_THREAD: &str = "\"main\" ";
const LOCK_HOLDER: &str = "held by thread ";
const OWN_LIBRARY: &str = "libastral";

fn threads(trace: &str) -> impl Iterator<Item = &str> {
    trace
        .split("\n\n")
        .map(str::trim)
        .filter(|block| block.starts_with('"'))
}

fn thread_number(block: &str) -> Option<&str> {
    let header = block.lines().next()?;

    header
        .split_once(" tid=")
        .and_then(|(_, rest)| rest.split_whitespace().next())
}

fn stack(block: &str) -> String {
    block
        .lines()
        .enumerate()
        .filter(|(index, line)| *index == 0 || !line.trim_start().starts_with("| "))
        .map(|(_, line)| line.trim())
        .collect::<Vec<_>>()
        .join("\n")
}

fn cut(text: &str, limit: usize) -> &str {
    &text[..text.floor_char_boundary(limit)]
}

#[must_use]
pub fn describe(trace: &str, limit: usize) -> Option<String> {
    let main = threads(trace).find(|block| block.starts_with(MAIN_THREAD))?;
    let holder = main
        .split_once(LOCK_HOLDER)
        .map(|(_, rest)| rest.trim_end_matches(')'))
        .and_then(|rest| rest.split(|end: char| !end.is_ascii_digit()).next());
    let mut report = String::new();

    if let Some(pressure) = trace
        .split_once(PRESSURE)
        .and_then(|(_, rest)| rest.trim_start().lines().next())
    {
        let _ = writeln!(report, "processor pressure: {pressure}\n");
    }

    report.push_str(cut(&stack(main), limit / ROOM_FOR_MAIN));

    let others = |wanted: &dyn Fn(&str) -> bool| {
        threads(trace)
            .filter(|block| *block != main && wanted(block))
            .map(stack)
            .collect::<Vec<_>>()
    };
    let is_holder = |block: &str| holder.is_some() && thread_number(block) == holder;

    for block in others(&is_holder).into_iter().chain(others(&|block| {
        !is_holder(block) && block.contains(OWN_LIBRARY)
    })) {
        report.push_str("\n\n");
        report.push_str(&block);
    }

    report.truncate(report.floor_char_boundary(limit));

    Some(report)
}
