use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;

const USAGE: &str =
    "usage: studio frames [--browser chrome|firefox|<path>] [--url <studio page>] [--budget <ms>]";
const PAGE: &str = "http://localhost:5179/studio";
pub const BUDGET_MS: f64 = 1000.0 / 120.0;
const PATIENCE: Duration = Duration::from_secs(240);
const POLL: Duration = Duration::from_millis(100);
const CHROMES: [&str; 5] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "google-chrome",
    "chromium",
    "chromium-browser",
];
const FIREFOXES: [&str; 3] = [
    "/Applications/Firefox.app/Contents/MacOS/firefox",
    "/Applications/Zen.app/Contents/MacOS/zen",
    "firefox",
];
const CHROME_FLAGS: [&str; 8] = [
    "--headless=new",
    "--no-first-run",
    "--no-sandbox",
    "--disable-extensions",
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan",
    "--ignore-gpu-blocklist",
    "--window-size=1500,1000",
];

#[derive(Deserialize, Debug)]
pub struct Frames {
    pub kind: String,
    pub frames: usize,
    pub median: f64,
    pub high: f64,
    pub worst: f64,
}

#[derive(Deserialize, Debug)]
pub struct Report {
    pub browser: String,
    pub drawing: String,
    pub problem: Option<String>,
    pub reports: Vec<Frames>,
}

struct Asked {
    browser: String,
    url: String,
    budget: f64,
}

struct Browser {
    child: Child,
    profile: PathBuf,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

fn read_arguments(arguments: &[String]) -> Result<Asked, String> {
    let mut asked = Asked {
        browser: "chrome".to_owned(),
        url: PAGE.to_owned(),
        budget: BUDGET_MS,
    };
    let mut rest = arguments.iter();

    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or(USAGE)?;

        match flag.as_str() {
            "--browser" => value.clone_into(&mut asked.browser),
            "--url" => value.clone_into(&mut asked.url),
            "--budget" => asked.budget = value.parse().map_err(|_| USAGE)?,
            _ => return Err(USAGE.to_owned()),
        }
    }

    Ok(asked)
}

fn on_path(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(|path| path.exists());
    }

    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(name))
        .find(|path| path.exists())
}

fn is_firefox(browser: &str) -> bool {
    ["firefox", "zen"]
        .iter()
        .any(|name| browser.to_lowercase().ends_with(name))
}

fn find_browser(wanted: &str) -> Result<PathBuf, String> {
    let known: &[&str] = match wanted {
        "chrome" => &CHROMES,
        "firefox" => &FIREFOXES,
        path => &[path],
    };

    known
        .iter()
        .find_map(|name| on_path(name))
        .ok_or_else(|| format!("Found no {wanted} to run"))
}

fn open(asked: &Asked, port: u16) -> Result<Browser, String> {
    let program = find_browser(&asked.browser)?;
    let profile = std::env::temp_dir().join(format!("astral-frames-{}", std::process::id()));
    std::fs::create_dir_all(&profile).map_err(|error| error.to_string())?;
    let joined = if asked.url.contains('?') { '&' } else { '?' };
    let url = format!("{}{joined}frames={port}", asked.url);
    let mut command = Command::new(&program);

    if is_firefox(&asked.browser) {
        command
            .args(["--headless", "--no-remote", "--profile"])
            .arg(&profile)
            .arg(&url);
    } else {
        command
            .args(CHROME_FLAGS)
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(&url);
    }

    let child = command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Failed to start {}: {error}", program.display()))?;

    Ok(Browser { child, profile })
}

fn received(stream: &TcpStream) -> Result<Report, String> {
    let failed = |error: std::io::Error| format!("Failed to read the report: {error}");
    let mut reader = BufReader::new(stream);
    let mut length = 0;

    loop {
        let mut line = String::new();
        reader.read_line(&mut line).map_err(failed)?;

        if line.trim().is_empty() {
            break;
        }

        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or_default();
        }
    }

    let mut body = vec![0; length];
    reader.read_exact(&mut body).map_err(failed)?;
    let mut answer = stream;
    let _ = answer.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");

    serde_json::from_slice(&body).map_err(|error| format!("Failed to read the report: {error}"))
}

fn wait(listener: &TcpListener) -> Result<Report, String> {
    let deadline = Instant::now() + PATIENCE;

    while Instant::now() < deadline {
        if let Ok((stream, _)) = listener.accept() {
            stream
                .set_nonblocking(false)
                .map_err(|error| error.to_string())?;

            return received(&stream);
        }

        std::thread::sleep(POLL);
    }

    Err("The studio never reported its frames".to_owned())
}

pub fn judge(report: &Report, budget: f64) -> Result<(), String> {
    if let Some(problem) = &report.problem {
        return Err(format!("The run broke off: {problem}"));
    }

    let slow: Vec<&str> = report
        .reports
        .iter()
        .filter(|frames| frames.frames == 0 || frames.high > budget)
        .map(|frames| frames.kind.as_str())
        .collect();

    if slow.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Over the {budget:.1} ms budget: {}",
            slow.join(", ")
        ))
    }
}

fn measure(asked: &Asked) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let browser = open(asked, port)?;
    let report = wait(&listener)?;
    drop(browser);
    println!("{} ({})", report.browser, report.drawing);

    for Frames {
        kind,
        frames,
        median,
        high,
        worst,
    } in &report.reports
    {
        println!(
            "{kind}: {frames} frames, median {median:.2} ms, 95% under {high:.2} ms, worst {worst:.2} ms"
        );
    }

    judge(&report, asked.budget)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let asked = read_arguments(arguments)?;

    measure(&asked).or_else(|problem| {
        println!("{problem}; measuring once more");
        measure(&asked)
    })
}
