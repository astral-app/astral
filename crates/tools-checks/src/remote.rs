//! Runs the Rust tests of unfinished work on another machine, the homelab, where CI's builds and passed tests are.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use astral_tools_build::repo;

const SCRIPT: &str = include_str!("../remote/tests.sh");
/// What the script is called over there, which a later run finds it by.
const NAME: &str = "astral-remote-tests";
const HOST: &str = "ASTRAL_REMOTE";
const SETTING: &str = "astral.remote";
const CHECKOUT: &str = ".local/share/astral-remote/work";
const REPOSITORY: &str = "https://github.com/astral-app/astral.git";

fn host() -> Result<String, String> {
    std::env::var(HOST)
        .ok()
        .or_else(|| repo::git(&["config", "--get", SETTING]).ok())
        .map(|host| host.trim().to_owned())
        .filter(|host| !host.is_empty() && !host.starts_with('-'))
        .ok_or_else(|| {
            format!("Name the machine first: git config {SETTING} <user@host>, or set {HOST}")
        })
}

fn git_with(index: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(arguments)
        .env("GIT_INDEX_FILE", index)
        .current_dir(repo::root()?)
        .output()
        .map_err(|error| format!("git: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// A commit of the working folder as it is now, on top of `base`. The branch and its index stay as they are.
fn unfinished_work(base: &str) -> Result<String, String> {
    let work = repo::scratch()?;
    let index = work.0.join("index");
    let current = repo::root()?.join(repo::git(&["rev-parse", "--git-path", "index"])?.trim());
    std::fs::copy(&current, &index)
        .map_err(|error| format!("Failed to copy {}: {error}", current.display()))?;
    git_with(&index, &["add", "--all"])?;
    let tree = git_with(&index, &["write-tree"])?;

    git_with(&index, &["commit-tree", "-p", base, "-m", "remote", &tree])
}

fn on_host(host: &str, arguments: &[&str], script: &str) -> Result<(), String> {
    let mut shell = Command::new("ssh")
        .args([host, "exec", "-a", NAME, "bash", "-s", "--"])
        .args(arguments)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("ssh: {error}"))?;

    shell
        .stdin
        .take()
        .ok_or("ssh takes no input")?
        .write_all(script.as_bytes())
        .map_err(|error| format!("ssh: {error}"))?;

    let status = shell.wait().map_err(|error| format!("ssh: {error}"))?;

    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("The tests on {host} ended with {status}"))
}

/// Sends the working folder there and runs the tests it can break.
pub fn test() -> Result<(), String> {
    let host = host()?;
    let base = repo::git(&["merge-base", "HEAD", "origin/main"])?
        .trim()
        .to_owned();
    let commit = unfinished_work(&base)?;

    on_host(
        &host,
        &[CHECKOUT, REPOSITORY, &base],
        "set -euo pipefail\nmkdir -p \"$1\"\ncd \"$1\"\n[ -d .git ] || git init --quiet\ngit cat-file -e \"$3^{commit}\" 2> /dev/null || git fetch --quiet --depth=1 \"$2\" \"$3\"\n",
    )?;
    repo::run(
        &repo::root()?,
        "git",
        &repo::strings(&[
            "push",
            "--quiet",
            "--force",
            &format!("{host}:{CHECKOUT}"),
            &format!("{commit}:refs/heads/remote-run"),
        ]),
    )?;

    on_host(&host, &[&commit, &base], SCRIPT)
}
