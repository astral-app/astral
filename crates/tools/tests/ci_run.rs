use std::collections::BTreeMap;

use astral_tools::ci_run::{Context, plan_job, script, substitute};

const WORKFLOW: &str = r#"
name: Example
on: push
env:
  SHARED: one
jobs:
  build:
    container:
      image: ghcr.io/example/image:1
    env:
      LEVEL: ${{ matrix.level }}
    steps:
      - uses: actions/checkout@0000000000000000000000000000000000000000
      - name: Compile
        working-directory: crates
        env:
          OUT: ${{ runner.temp }}/out
        run: echo "$LEVEL" > "$OUT"
      - if: github.event_name == 'push'
        run: echo ${{ secrets.TOKEN }}
"#;

fn context() -> Context {
    Context {
        job: "build".to_owned(),
        sha: "abc".to_owned(),
        matrix: BTreeMap::from([("level".to_owned(), "3".to_owned())]),
    }
}

#[test]
fn a_job_becomes_its_run_steps_in_its_container() {
    let plan = plan_job("example.yml", WORKFLOW, &context())
        .unwrap()
        .expect("the build job");

    assert_eq!(plan.image, "ghcr.io/example/image:1");
    assert_eq!(plan.env["SHARED"], "one");
    assert_eq!(plan.env["LEVEL"], "3");
    assert_eq!(plan.skipped.len(), 1);
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].name, "Compile");
    assert_eq!(plan.steps[0].env["OUT"], "/tmp/runner/out");
    assert_eq!(plan.steps[0].directory.as_deref(), Some("crates"));
    assert_eq!(plan.unknown, ["secrets.TOKEN"]);
}

#[test]
fn a_missing_job_is_none() {
    let mut other = context();
    other.job = "deploy".to_owned();

    assert!(plan_job("example.yml", WORKFLOW, &other).unwrap().is_none());
}

#[test]
fn the_script_runs_each_step_in_its_folder_and_carries_github_env() {
    let plan = plan_job("example.yml", WORKFLOW, &context())
        .unwrap()
        .expect("the build job");
    let script = script(&plan);

    assert!(script.contains("cd '/work/crates'"));
    assert!(script.contains("echo \"$LEVEL\" > \"$OUT\""));
    assert!(script.contains("export \"$line\""));
    assert!(script.find("Compile").unwrap() < script.find("github.event_name").unwrap());
}

#[test]
fn expressions_known_locally_are_filled_in() {
    let mut unknown = Vec::new();

    assert_eq!(
        substitute(
            "${{ github.workspace }}/${{ matrix.level }} ${{ env.HOME }}",
            &context(),
            &mut unknown
        ),
        "/work/3 ${HOME}"
    );
    assert!(unknown.is_empty());
}
