use std::io::Write;
use std::process::{Command, Stdio};

/// Runs curl and returns what it printed. The headers reach it over its input, so a token in them
/// never shows in the list of processes.
pub fn curl(headers: &[String], arguments: &[&str]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("curl")
        .args(["--config", "-", "--silent", "--show-error"])
        .args(["--location", "--connect-timeout", "15"])
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("curl: {error}"))?;
    let config: String = headers
        .iter()
        .map(|header| format!("header = \"{header}\"\n"))
        .collect();
    child
        .stdin
        .take()
        .ok_or("curl takes no input")?
        .write_all(config.as_bytes())
        .map_err(|error| format!("curl: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("curl: {error}"))?;

    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

pub fn bearer(token: &str) -> String {
    format!("Authorization: Bearer {token}")
}

/// Works through items on several threads and gathers what went wrong.
pub fn each_at_once<T: Sync>(
    items: &[T],
    threads: usize,
    work: impl Fn(&T) -> Result<(), String> + Sync,
) -> Result<(), String> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next = AtomicUsize::new(0);
    let problems = Mutex::new(Vec::new());

    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(problem) = work(item)
                        && let Ok(mut problems) = problems.lock()
                    {
                        problems.push(problem);
                    }
                }
            });
        }
    });

    let problems = problems.into_inner().map_err(|error| error.to_string())?;

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
