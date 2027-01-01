mod build;
mod source;
mod trial;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use astral_tools_build::flags::Flags;
use astral_tools_build::repo;

pub use source::{Mutant, Switched, Written, read_list, switch};
pub use trial::Verdict;

const PACKAGES: [&str; 2] = ["astral-core", "astral-lua"];
const TEST: &str = "core";

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn listed(root: &Path, diff: &str) -> Result<Vec<Mutant>, String> {
    let mut command = Command::new("cargo-mutants");
    command
        .args(["mutants", "--list", "--json"])
        .current_dir(root);

    for package in PACKAGES {
        command.args(["-p", package]);
    }

    if !diff.is_empty() {
        command.args(["--in-diff", diff]);
    }

    let output = command.output().map_err(text)?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }

    if output.stdout.trim_ascii().is_empty() {
        return Ok(Vec::new());
    }

    read_list(&String::from_utf8_lossy(&output.stdout))
}

/// Every nth mistake, so each part holds a bit of every file.
fn part(mutants: Vec<Mutant>, shard: &str) -> Result<Vec<Mutant>, String> {
    if shard.is_empty() {
        return Ok(mutants);
    }

    let (index, count) = shard
        .split_once('/')
        .and_then(|(index, count)| Some((index.parse().ok()?, count.parse().ok()?)))
        .filter(|(index, count): &(usize, usize)| index < count)
        .ok_or("--shard takes a part such as 0/10")?;

    Ok(mutants.into_iter().skip(index).step_by(count).collect())
}

/// Only the mistakes a file names, such as the ones an earlier run missed.
fn named(mutants: Vec<Mutant>, file: &str) -> Result<Vec<Mutant>, String> {
    if file.is_empty() {
        return Ok(mutants);
    }

    let names = std::fs::read_to_string(file).map_err(text)?;
    let names: BTreeSet<&str> = names.lines().collect();

    Ok(mutants
        .into_iter()
        .filter(|mutant| names.contains(mutant.name.as_str()))
        .collect())
}

fn write_results(
    folder: &Path,
    mutants: &[Mutant],
    verdicts: &[Verdict],
) -> Result<BTreeMap<Verdict, usize>, String> {
    std::fs::create_dir_all(folder).map_err(text)?;
    let mut counts = BTreeMap::new();

    for (verdict, file) in [
        (Verdict::Caught, "caught.txt"),
        (Verdict::TimedOut, "timeout.txt"),
        (Verdict::Missed, "missed.txt"),
        (Verdict::NeverRun, "never-run.txt"),
        (Verdict::Refused, "unviable.txt"),
        (Verdict::Elsewhere, "elsewhere.txt"),
        (Verdict::Untested, "untested.txt"),
    ] {
        let names: Vec<&str> = mutants
            .iter()
            .zip(verdicts)
            .filter(|(_, given)| **given == verdict)
            .map(|(mutant, _)| mutant.name.as_str())
            .collect();
        counts.insert(verdict, names.len());
        let lines: String = names.iter().map(|name| format!("{name}\n")).collect();
        std::fs::write(folder.join(file), lines).map_err(text)?;
    }

    Ok(counts)
}

/// Builds the tests once with all deliberate mistakes in them, then makes one mistake per run.
pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("mutants")
        .string("shard", "")
        .string("in-diff", "")
        .string("names", "")
        .string("jobs", "2")
        .string("minutes", "150")
        .string("output", "mutants.out")
        .parse(arguments)?
        .nothing_else()?;
    let number = |name: &str| {
        flags
            .get(name)
            .parse::<u64>()
            .map_err(|_| format!("--{name} takes a number"))
    };
    let jobs = usize::try_from(number("jobs")?).map_err(text)?;
    let began = Instant::now();
    let until = began + Duration::from_secs(number("minutes")? * 60);
    let root = repo::root()?;
    let mutants = part(listed(&root, &flags.get("in-diff"))?, &flags.get("shard"))?;
    let mutants = named(mutants, &flags.get("names"))?;
    let output = PathBuf::from(flags.get("output"));

    if mutants.is_empty() {
        println!("no mistakes to make here");

        return write_results(&output, &[], &[]).map(|_| ());
    }

    eprintln!("writing {} mistakes into the sources", mutants.len());
    let built = build::build(&root, &mutants, PACKAGES[0], TEST)?;
    eprintln!("built after {} s", began.elapsed().as_secs());
    let notes = std::env::temp_dir().join(format!("astral-mutants-{}", std::process::id()));
    std::fs::create_dir_all(&notes).map_err(text)?;
    let verdicts = trial::all(&built, &mutants, &notes, jobs, until);
    let _ = std::fs::remove_dir_all(&notes);
    let counts = write_results(&output, &mutants, &verdicts?)?;
    println!(
        "{} noticed, {} ran too long, {} not noticed, {} in code no test runs, {} do not compile, {} outside functions, {} not tested, {} s",
        counts[&Verdict::Caught],
        counts[&Verdict::TimedOut],
        counts[&Verdict::Missed],
        counts[&Verdict::NeverRun],
        counts[&Verdict::Refused],
        counts[&Verdict::Elsewhere],
        counts[&Verdict::Untested],
        began.elapsed().as_secs(),
    );

    Ok(())
}
