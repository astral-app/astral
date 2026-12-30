use std::collections::BTreeMap;

use serde_json::Value;

const TESTS_IN_ONE_PROGRAM: &str = "/tests/main.rs";
const DOCUMENTATION: [&str; 2] = [".md", ".mdx"];

/// Which tests of each package run: all of them, or the named files of its `tests` folder.
pub type TestScope = BTreeMap<String, Option<Vec<String>>>;

pub struct RepositoryReads {
    pub compiles: Vec<String>,
    pub tests: BTreeMap<String, Vec<String>>,
    pub in_one_program: bool,
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|text| text.as_str().map(str::to_owned))
        .collect()
}

fn touches(folders: &[String], files: &[String]) -> bool {
    files
        .iter()
        .filter(|file| {
            !DOCUMENTATION
                .iter()
                .any(|extension| file.ends_with(extension))
        })
        .any(|file| {
            folders.iter().any(|folder| {
                file.strip_prefix(folder.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        })
}

impl RepositoryReads {
    pub fn of(package: &Value) -> Self {
        let listed = &package["metadata"]["repository"];
        let tests = listed["tests"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, folders)| (name.clone(), texts(folders)))
            .collect();
        let in_one_program = package["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|target| target["src_path"].as_str())
            .any(|source| source.ends_with(TESTS_IN_ONE_PROGRAM));

        Self {
            compiles: texts(&listed["compiles"]),
            tests,
            in_one_program,
        }
    }

    pub fn compiles_any(&self, files: &[String]) -> bool {
        touches(&self.compiles, files)
    }

    pub fn tests_reading(&self, files: &[String]) -> Vec<String> {
        self.tests
            .iter()
            .filter(|(_, folders)| touches(folders, files))
            .map(|(name, _)| name.clone())
            .collect()
    }
}

fn chosen_tests(names: &[String], in_one_program: bool) -> String {
    if in_one_program {
        return format!("test(/^({})::/)", names.join("|"));
    }

    names
        .iter()
        .map(|name| format!("binary(={name})"))
        .collect::<Vec<_>>()
        .join(" | ")
}

pub fn filterset(scope: &TestScope, in_one_program: impl Fn(&str) -> bool) -> Option<String> {
    if scope.values().all(Option::is_none) {
        return None;
    }

    let packages: Vec<String> = scope
        .iter()
        .map(|(package, tests)| match tests {
            None => format!("package(={package})"),
            Some(names) => format!(
                "(package(={package}) & ({}))",
                chosen_tests(names, in_one_program(package))
            ),
        })
        .collect();

    Some(packages.join(" | "))
}
