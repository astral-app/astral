use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use super::source::{Mutant, Switched, by_file, switch};

const SWITCH: &str = include_str!("mutant_switch.rs");
const MOST_ROUNDS: usize = 12;

/// The sources with every mistake in them. Dropping this writes the originals back.
struct Planted {
    root: PathBuf,
    originals: BTreeMap<PathBuf, String>,
    created: Vec<PathBuf>,
}

impl Drop for Planted {
    fn drop(&mut self) {
        for (path, text) in &self.originals {
            if let Err(error) = std::fs::write(path, text) {
                eprintln!("{} still holds mistakes: {error}", path.display());
            }
        }

        for path in &self.created {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl Planted {
    fn start(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            originals: BTreeMap::new(),
            created: Vec::new(),
        }
    }

    fn original(&mut self, path: &Path) -> Result<String, String> {
        if let Some(original) = self.originals.get(path) {
            return Ok(original.clone());
        }

        let original = std::fs::read_to_string(path).map_err(text)?;
        self.originals.insert(path.to_owned(), original.clone());

        Ok(original)
    }

    /// Gives a crate the function that says which mistake to make.
    fn add_switch(&mut self, source: &Path) -> Result<(), String> {
        let path = source.join("mutant_switch.rs");

        if self.created.contains(&path) {
            return Ok(());
        }

        let library = source.join("lib.rs");
        let original = self.original(&library)?;
        std::fs::write(&library, format!("{original}\nmod mutant_switch;\n")).map_err(text)?;
        std::fs::write(&path, SWITCH).map_err(text)?;
        self.created.push(path);

        Ok(())
    }

    /// Writes the mistakes into their files, a round at a time as some turn out not to compile.
    fn plant(
        &mut self,
        mutants: &[Mutant],
        dropped: &BTreeSet<u32>,
    ) -> Result<BTreeMap<String, Switched>, String> {
        let left: Vec<Mutant> = mutants
            .iter()
            .filter(|mutant| !dropped.contains(&mutant.id))
            .cloned()
            .collect();
        let with_mistakes = by_file(&left);
        let mut switched = BTreeMap::new();

        for name in by_file(mutants).keys() {
            let path = self.root.join(name);
            self.add_switch(&source_folder(&path)?)?;
            let original = self.original(&path)?;
            let none = Vec::new();
            let result = switch(&original, with_mistakes.get(name).unwrap_or(&none))
                .map_err(|error| format!("{name}: {error}"))?;
            let written = if path.ends_with("src/lib.rs") {
                format!("{}\nmod mutant_switch;\n", result.text)
            } else {
                result.text.clone()
            };

            if std::fs::read_to_string(&path).map_err(text)? != written {
                std::fs::write(&path, written).map_err(text)?;
            }

            switched.insert(name.clone(), result);
        }

        Ok(switched)
    }
}

fn source_folder(path: &Path) -> Result<PathBuf, String> {
    path.ancestors()
        .find(|folder| folder.join("lib.rs").is_file() && folder.ends_with("src"))
        .map(Path::to_owned)
        .ok_or_else(|| format!("{} is in no library", path.display()))
}

fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO_FOR_MUTANTS").unwrap_or_else(|| "cargo".into()))
}

fn messages(root: &Path, arguments: &[&str]) -> Result<(bool, Vec<Value>), String> {
    let output = cargo()
        .args(arguments)
        .args(["--message-format=json"])
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()
        .map_err(text)?;
    let messages = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();

    Ok((output.status.success(), messages))
}

fn places<'a>(span: &'a Value, found: &mut Vec<(&'a str, usize)>) {
    if let (Some(file), Some(line)) = (span["file_name"].as_str(), span["line_start"].as_u64()) {
        found.push((file, usize::try_from(line).unwrap_or_default()));
    }

    if span["expansion"]["span"].is_object() {
        places(&span["expansion"]["span"], found);
    }
}

/// The mistakes an error belongs to: the one whose copy it points into, or else all of the function around it.
fn blamed(error: &Value, switched: &BTreeMap<String, Switched>) -> Vec<u32> {
    let none = Vec::new();
    let spans = error["spans"].as_array().unwrap_or(&none);
    let (first, others): (Vec<_>, Vec<_>) =
        spans.iter().partition(|span| span["is_primary"] == true);

    for spans in [first, others] {
        let mut pointed = Vec::new();

        for span in spans {
            places(span, &mut pointed);
        }

        for whole in [false, true] {
            for (file, line) in &pointed {
                let Some(file) = switched.get(*file) else {
                    continue;
                };
                let written = if whole { &file.functions } else { &file.copies };
                let hit = written
                    .iter()
                    .find(|written| (written.first_line..=written.last_line).contains(line));

                if let Some(hit) = hit {
                    return hit.ids.clone();
                }
            }
        }
    }

    Vec::new()
}

pub struct Built {
    /// The test program with every mistake that compiles.
    pub program: PathBuf,
    pub folder: PathBuf,
    /// Mistakes the compiler refuses.
    pub refused: BTreeSet<u32>,
    /// The number each function reports when a test runs it, by the mistakes in it.
    pub reported_as: BTreeMap<u32, u32>,
    _planted: Planted,
}

fn refusals(
    messages: &[Value],
    switched: &BTreeMap<String, Switched>,
) -> Result<BTreeSet<u32>, String> {
    let errors: Vec<&Value> = messages
        .iter()
        .map(|message| &message["message"])
        .filter(|message| message["level"] == "error")
        .collect();
    let refused: BTreeSet<u32> = errors
        .iter()
        .flat_map(|error| blamed(error, switched))
        .collect();

    if refused.is_empty() {
        let first = errors
            .iter()
            .find_map(|error| error["rendered"].as_str())
            .unwrap_or("cargo failed without an error");

        return Err(format!("this does not come from a mistake:\n{first}"));
    }

    Ok(refused)
}

/// Writes every mistake into the sources, leaves out those that do not compile, and builds one test program.
pub fn build(root: &Path, mutants: &[Mutant], package: &str, test: &str) -> Result<Built, String> {
    let mut planted = Planted::start(root);
    let mut refused = BTreeSet::new();

    for round in 1..=MOST_ROUNDS {
        let switched = planted.plant(mutants, &refused)?;
        let (checked, messages) = messages(root, &["check", "-q", "-p", package, "--lib"])?;

        if checked {
            return finish(root, planted, refused, &switched, (package, test));
        }

        let more = refusals(&messages, &switched)?;
        eprintln!("round {round}: {} mistakes do not compile", more.len());
        refused.extend(more);
    }

    Err(format!("still does not compile after {MOST_ROUNDS} rounds"))
}

fn finish(
    root: &Path,
    planted: Planted,
    refused: BTreeSet<u32>,
    switched: &BTreeMap<String, Switched>,
    (package, test): (&str, &str),
) -> Result<Built, String> {
    let (built, messages) = messages(
        root,
        &["test", "-q", "--no-run", "-p", package, "--test", test],
    )?;
    let artifact = messages.iter().find(|message| {
        message["reason"] == "compiler-artifact"
            && message["target"]["name"] == test
            && message["executable"].is_string()
    });

    let Some(artifact) = artifact.filter(|_| built) else {
        return Err("the tests do not build with the mistakes in".to_owned());
    };
    let path = |value: &Value| value.as_str().map(PathBuf::from).unwrap_or_default();
    let folder = path(&artifact["manifest_path"])
        .parent()
        .map(Path::to_owned)
        .unwrap_or_default();

    Ok(Built {
        program: path(&artifact["executable"]),
        folder,
        refused,
        reported_as: switched
            .values()
            .flat_map(|file| &file.functions)
            .flat_map(|function| function.ids.iter().map(|id| (*id, function.ids[0])))
            .collect(),
        _planted: planted,
    })
}
