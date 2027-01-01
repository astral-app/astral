use astral_tools::workflows::space_workflow;

#[test]
fn separates_jobs_and_steps() {
    let input = "name: ci\n\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n      - name: Build\n        run: |\n          echo one\n          - not a step\n      # a comment\n      - run: echo two\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo three\n";
    let want = "name: ci\n\njobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n\n      - name: Build\n        run: |\n          echo one\n          - not a step\n\n      # a comment\n      - run: echo two\n\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo three\n";
    assert_eq!(space_workflow(input), want);
    assert_eq!(space_workflow(want), want);
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn lint_workflow(source: &str) -> Vec<String> {
    astral_tools::workflow_lint::lint("w.yml", source, &["avrea-4".to_owned()])
}

#[test]
fn a_clean_workflow_has_no_problems() {
    let source = format!(
        "on: push\njobs:\n  build:\n    runs-on: avrea-4\n    steps:\n      - id: hash\n        uses: actions/checkout@{SHA}\n      - run: echo ${{{{ steps.hash.outputs.value }}}}\n  test:\n    needs: build\n    if: ${{{{ needs.build.result == 'success' && !cancelled() }}}}\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{{{ matrix.os }}}} ${{{{ format('{{0}}', github.sha) }}}}\n"
    );
    assert_eq!(lint_workflow(&source), Vec::<String>::new());
}

#[test]
fn workflow_mistakes_are_reported() {
    let source = "on: push\njobs:\n  a:\n    runs-on: mystery-runner\n    needs: [b, ghost]\n    steps:\n      - uses: actions/checkout@v4\n      - run: echo ${{ steps.missing.outputs.x }} ${{ neeeds.b }}\n      - uses: actions/cache@v1\n        run: echo both\n      - name: nothing\n  b:\n    needs: a\n    steps:\n      - if: unknownfn()\n        run: echo ${{ unclosed\n";
    let problems = lint_workflow(source).join("\n");

    for expected in [
        "unknown runner label `mystery-runner`",
        "needs unknown job `ghost`",
        "pin `actions/checkout@v4` to a full commit SHA",
        "no step with id `missing`",
        "unknown context `neeeds`",
        "has both `uses` and `run`",
        "needs `uses` or `run`",
        "job `b`: needs `runs-on`",
        "its needs form a cycle",
        "unknown function `unknownfn()`",
        "unclosed expression",
    ] {
        assert!(
            problems.contains(expected),
            "missing `{expected}` in:\n{problems}"
        );
    }
}

#[test]
fn parallel_steps_are_checked_like_any_other() {
    let source = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - parallel:\n          - id: one\n            run: echo\n          - uses: actions/checkout@v4\n      - wait-all:\n      - run: echo ${{ steps.one.outputs.x }}\n";
    let problems = lint_workflow(source);

    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("step 2: pin `actions/checkout@v4`"));
}

#[test]
fn needs_references_must_be_declared_needs() {
    let source = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo\n  b:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{ needs.a.result }}\n";
    assert!(
        lint_workflow(source)
            .join("\n")
            .contains("`needs.a` is not in this job's needs")
    );
}

#[test]
fn yaml_is_formatted_with_single_blank_lines_and_a_final_newline() {
    let formatted = astral_tools::yaml_format::format_yaml("\n\non: push  \r\n\n\n\njobs: {}");
    assert_eq!(formatted, "on: push\n\njobs: {}\n");
    assert!(astral_tools::yaml_format::problems("x.yml", &formatted).is_empty());
    assert!(!astral_tools::yaml_format::problems("x.yml", "a: [1\n").is_empty());
    assert!(!astral_tools::yaml_format::problems("x.yml", "a:\n\t- b\n").is_empty());
}

#[test]
fn deploy_workflow_ignores_exactly_the_deploy_ignore_paths() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ignore =
        std::fs::read_to_string(root.join("apps/web/deploy-ignore")).expect("deploy-ignore");
    let workflow =
        std::fs::read_to_string(root.join(".github/workflows/deploy.yml")).expect("deploy.yml");
    let wanted: Vec<String> = ignore
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|path| {
            if root.join(path).is_dir() {
                format!("{path}/**")
            } else {
                path.to_owned()
            }
        })
        .collect();
    let listed: Vec<String> = workflow
        .lines()
        .skip_while(|line| line.trim() != "paths-ignore:")
        .skip(1)
        .take_while(|line| line.trim_start().starts_with("- "))
        .map(|line| {
            line.trim()
                .trim_start_matches("- ")
                .trim_matches('"')
                .to_owned()
        })
        .collect();
    assert_eq!(listed, wanted);
}

fn run_to_restart(runs: &str) -> String {
    let release = std::fs::read_to_string(astral_tools::repo::path(&[
        ".github",
        "workflows",
        "release.yml",
    ]))
    .unwrap();
    let filter = release
        .split_once("--argjson most \"$MOST_ATTEMPTS\" '")
        .and_then(|(_, rest)| rest.split_once("' <<<"))
        .map(|(filter, _)| filter)
        .expect("release.yml picks a cancelled run to restart");
    let output = std::process::Command::new("jq")
        .args(["-rn", "--argjson", "most", "3", "--argjson", "runs", runs])
        .arg(format!("$runs | {filter}"))
        .output()
        .expect("jq runs");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_beta_restarts_only_a_cancelled_test_run() {
    let cancelled = r#"{"id":7,"conclusion":"cancelled","run_attempt":1}"#;
    let failed = r#"{"id":8,"conclusion":"failure","run_attempt":1}"#;
    let given_up = r#"{"id":9,"conclusion":"cancelled","run_attempt":3}"#;

    assert_eq!(run_to_restart(&format!("[{cancelled}]")), "7");
    assert_eq!(run_to_restart(&format!("[{cancelled},{given_up}]")), "7");
    assert_eq!(run_to_restart(&format!("[{failed}]")), "");
    assert_eq!(run_to_restart(&format!("[{cancelled},{failed}]")), "");
    assert_eq!(run_to_restart(&format!("[{given_up}]")), "");
}

#[path = "../../../.github/actions/cli-key/closure.rs"]
#[allow(dead_code)]
pub mod closure;

fn phone_pattern(
    root: &std::path::Path,
    crates: &std::collections::BTreeSet<std::path::PathBuf>,
) -> regex::Regex {
    let inputs = std::fs::read_to_string(root.join(".github/actions/app-changes/inputs"))
        .expect("the phone apps' inputs");
    let crates: Vec<String> = crates
        .iter()
        .filter_map(|folder| Some(folder.strip_prefix(root).ok()?.display().to_string()))
        .collect();
    let inputs: Vec<&str> = inputs.lines().collect();
    let pattern = format!("^(({})/|{})", crates.join("|"), inputs.join("|"));

    regex::Regex::new(&pattern).expect("a valid pattern")
}

#[test]
fn ci_builds_the_phone_apps_for_every_file_compiled_into_them() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository");
    let starts = ["apps/ios", "apps/android/native"].map(str::to_owned);
    let crates = closure::closure(&root, &starts);
    let pattern = phone_pattern(&root, &crates);
    let included = regex::Regex::new(r#"include_(?:str|bytes)!\(\s*"([^"]+)""#).expect("pattern");
    let mut files = 0;

    for folder in &crates {
        for source in astral_tools::files::glob(&folder.join("src/**/*.rs")) {
            let text = std::fs::read_to_string(&source).expect("source");

            for (_, [path]) in included.captures_iter(&text).map(|found| found.extract()) {
                let file = source
                    .with_file_name(path)
                    .canonicalize()
                    .unwrap_or_else(|error| {
                        panic!("{} includes {path}: {error}", source.display())
                    });
                let file = file.strip_prefix(&root).expect("inside the repository");
                files += 1;
                assert!(
                    pattern.is_match(&file.to_string_lossy()),
                    "{} is compiled into a phone app, and app-changes does not list it",
                    file.display()
                );
            }
        }
    }

    assert!(files > 0);
    assert!(pattern.is_match("Cargo.lock"));
    assert!(pattern.is_match("crates/core/src/lib.rs"));
    assert!(!pattern.is_match("crates/studio/src/lib.rs"));
    assert!(!pattern.is_match(".github/workflows/nightly.yml"));
}

#[test]
fn ci_tests_every_crate_the_workspace_leaves_out() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workspace: toml::Table = std::fs::read_to_string(root.join("Cargo.toml"))
        .expect("Cargo.toml")
        .parse()
        .expect("a manifest");
    let workflow = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("ci.yml");
    let tested: Vec<&str> = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("standalone=\"")?.strip_suffix('"'))
        .expect("the crates outside the workspace")
        .split(' ')
        .collect();
    let excluded: Vec<&str> = workspace["workspace"]["exclude"]
        .as_array()
        .expect("excluded crates")
        .iter()
        .filter_map(toml::Value::as_str)
        .filter(|folder| !folder.ends_with("/fuzz"))
        .filter(|folder| root.join(folder).join("Cargo.lock").exists())
        .collect();

    assert_eq!(tested, excluded);
}

#[test]
fn ci_on_main_compares_with_a_commit_that_passed() {
    let workflow = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/ci.yml"),
    )
    .expect("ci.yml");

    assert!(workflow.contains("|| steps.passed.outputs.commit }}"));
    assert!(!workflow.contains("github.event.before"));
}

const LEFT_OUT_OF_THE_CLI_KEY: &str = "{tests,benches,fuzz,proofs}";

#[test]
fn the_cli_key_leaves_out_only_files_the_cli_is_not_made_of() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository");
    let action = std::fs::read_to_string(root.join(".github/actions/cli-key/action.yml"))
        .expect("the cli-key action");
    let left_out =
        regex::Regex::new(r"^crates/[^/]+/(tests|benches|fuzz|proofs)/").expect("folders");
    let named = regex::Regex::new(
        r#"(?:(include(?:_str|_bytes)?!\(\s*|#\[path = )|CARGO_MANIFEST_DIR"\),\s*)"([^"]+)""#,
    )
    .expect("pattern");
    let mut files = 0;

    assert!(action.contains(LEFT_OUT_OF_THE_CLI_KEY));

    for folder in closure::closure(&root, &["crates/tools".to_owned()]) {
        for source in astral_tools::files::glob(&folder.join("**/*.rs")) {
            let relative = source.strip_prefix(&root).expect("inside the repository");

            if left_out.is_match(&relative.to_string_lossy()) {
                continue;
            }

            let text = std::fs::read_to_string(&source).expect("source");

            for found in named.captures_iter(&text) {
                let path = found[2].trim_start_matches('/');

                let start = match found.get(1) {
                    Some(_) => source.parent().expect("a folder"),
                    None => folder.as_path(),
                };

                let Ok(file) = start.join(path).canonicalize() else {
                    continue;
                };

                let Ok(file) = file.strip_prefix(&root) else {
                    continue;
                };

                files += 1;
                assert!(
                    !left_out.is_match(&file.to_string_lossy()),
                    "{} is compiled into the CLI from {}, and cli-key leaves it out",
                    file.display(),
                    relative.display()
                );
            }
        }
    }

    assert!(files > 0);
}

#[test]
fn everything_installs_the_same_build_cache() {
    let read = |path: &str| std::fs::read_to_string(repository().join(path)).expect(path);

    let find = |text: &str, pattern: &str| -> Vec<String> {
        regex::Regex::new(pattern)
            .expect("pattern")
            .captures_iter(text)
            .map(|found| found[1].to_owned())
            .collect()
    };

    let image = find(
        &read(".github/ci-image/Dockerfile"),
        r"(?m)^ARG MBX_VERSION=(\S+)$",
    );

    let [wanted] = image.as_slice() else {
        panic!("the CI image names one mbx version, not {image:?}");
    };

    let mut pins = 0;

    for workflow in astral_tools::files::glob(&repository().join(".github/workflows/*.yml")) {
        let text = std::fs::read_to_string(&workflow).expect("workflow");
        let versions = find(
            &text,
            r#"uses: jdx/mr-boxington-action@(?:.*\n)*?\s+version: "([^"]+)""#,
        );
        assert_eq!(
            versions.len(),
            text.matches("uses: jdx/mr-boxington-action@").count(),
            "{} leaves a version out",
            workflow.display()
        );
        pins += versions.len();
        assert!(
            versions.iter().all(|version| version == wanted),
            "{} installs mbx {versions:?} and the CI image {wanted}",
            workflow.display()
        );
    }

    assert!(pins > 0);
    assert_eq!(
        find(&read("README.md"), r"install mbx --locked --version (\S+)"),
        [wanted.as_str()]
    );
    assert_eq!(
        find(
            &read("crates/tools/cli/doctor.rs"),
            r"install mr-boxington (\S+)"
        ),
        [wanted.as_str()]
    );
}

fn repository() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct CiJob {
    name: String,
    needs: Vec<String>,
    condition: String,
}

fn ci_jobs() -> Vec<CiJob> {
    let workflow =
        std::fs::read_to_string(repository().join(".github/workflows/ci.yml")).expect("ci.yml");
    let (_, jobs) = workflow.split_once("\njobs:\n").expect("jobs");
    let heading = regex::Regex::new(r"(?m)^  ([\w-]+):$").expect("pattern");
    let names = heading
        .captures_iter(jobs)
        .map(|found| found.extract::<1>().1[0].to_owned());

    let field = |body: &str, key: &str| -> String {
        body.lines()
            .find_map(|line| line.strip_prefix(&format!("    {key}: ")))
            .unwrap_or_default()
            .to_owned()
    };

    names
        .zip(heading.split(jobs).skip(1))
        .map(|(name, body)| CiJob {
            name,
            needs: field(body, "needs")
                .split(['[', ']', ',', ' '])
                .filter(|need| !need.is_empty())
                .map(str::to_owned)
                .collect(),
            condition: field(body, "if"),
        })
        .collect()
}

#[test]
fn ci_goes_on_when_the_stored_cli_makes_its_build_unneeded() {
    let jobs = ci_jobs();
    let mut waiting = vec!["cli".to_owned()];
    let mut stopped = Vec::new();

    while let Some(before) = waiting.pop() {
        for job in jobs.iter().filter(|job| job.needs.contains(&before)) {
            waiting.push(job.name.clone());

            if !job.condition.contains("!cancelled()") {
                stopped.push(job.name.as_str());
            }
        }
    }

    assert!(
        jobs.iter()
            .any(|job| job.name == "check" && job.needs.contains(&"cli".to_owned()))
    );
    assert_eq!(stopped, Vec::<&str>::new());
}

#[test]
fn the_rust_checks_start_without_the_whole_cli() {
    let jobs = ci_jobs();

    for started in ["rust-lint", "rust-build", "rust-homelab", "rust"] {
        let mut waiting = vec![started.to_owned()];

        while let Some(name) = waiting.pop() {
            assert_ne!(name, "cli", "{started} waits for the CLI");
            let job = jobs.iter().find(|job| job.name == name).expect("a job");
            waiting.extend(job.needs.iter().cloned());
        }
    }
}

#[test]
fn the_starter_is_made_of_no_other_crate() {
    let root = repository().canonicalize().expect("repository");
    let crates = closure::closure(&root, &["crates/start".to_owned()]);

    assert_eq!(crates, [root.join("crates/start")].into());
}
