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
mod closure;

fn phone_pattern(
    root: &std::path::Path,
    crates: &std::collections::BTreeSet<std::path::PathBuf>,
) -> regex::Regex {
    let workflow = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("ci.yml");
    let listed: Vec<String> = crates
        .iter()
        .filter_map(|folder| Some(folder.strip_prefix(root).ok()?.display().to_string()))
        .collect();
    let pattern = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("phone=\"")?.strip_suffix('"'))
        .expect("the phone apps' inputs")
        .replace("$crates", &listed.join("|"));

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
                    "{} is compiled into a phone app, and ci.yml does not list it",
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

fn ahead_of(place: &str, since: u64, main: bool, labels: &str) -> String {
    let workflow = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.github/workflows/runners.yml"),
    )
    .expect("runners.yml");
    let filter = workflow
        .split_once("--argjson now \"$(date +%s)\" '")
        .and_then(|(_, rest)| rest.split_once("' <<<"))
        .map(|(filter, _)| filter)
        .expect("runners.yml orders the queue");
    let turn = format!(r#"{{"run":"1","main":{main},"since":{since},"until":900}}"#);
    let output = std::process::Command::new("jq")
        .args(["-rn", "--arg", "place", place, "--argjson", "turn", &turn])
        .args(["--argjson", "now", "500", "--argjson", "labels", labels])
        .arg(format!("[$labels] | {filter}"))
        .output()
        .expect("jq runs");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn waiting(run: u64, main: bool, since: u64, until: u64) -> String {
    let turn =
        format!(r#"{{\"run\":\"{run}\",\"main\":{main},\"since\":{since},\"until\":{until}}}"#);
    format!(r#"{{"name":"runner-wait-{run}","node_id":"L{run}","description":"{turn}"}}"#)
}

#[test]
fn main_and_then_the_longest_wait_get_the_homelab_first() {
    let labels = format!(
        r#"[{},{},{},{{"name":"bug","node_id":"B","description":null}}]"#,
        waiting(2, false, 100, 900),
        waiting(3, true, 200, 900),
        waiting(4, false, 50, 400),
    );

    assert_eq!(
        ahead_of("runner-wait-9", 150, false, &labels),
        "L3 3 false\nL4 4 true\nL2 2 false"
    );
    assert_eq!(ahead_of("runner-wait-9", 150, true, &labels), "L4 4 true");
    assert_eq!(
        ahead_of("runner-wait-2", 100, false, &labels),
        "L3 3 false\nL4 4 true"
    );
}
