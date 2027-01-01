use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use astral_start::remembered::{
    Checkout, changed, configuration, paths_read, programs, record, report,
};

fn checkout(name: &str) -> (PathBuf, Checkout) {
    let root =
        std::env::temp_dir().join(format!("astral-remembered-{name}-{}", std::process::id()));
    std::fs::create_dir_all(root.join("notes")).expect("a folder");
    std::fs::write(root.join("notes/a.md"), "one").expect("a file");
    let checkout = Checkout::new(&root, &root.join("kept"), "tree\nblob notes/known.md\n");

    (root, checkout)
}

fn paths(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_trace_names_what_a_test_read_but_not_what_it_made() {
    let (root, checkout) = checkout("trace");
    let here = root.display();
    let trace = format!(
        "12  execve(\"{here}/target/debug/astral\", [\"astral\", \"lint\"], 0x7ffe) = 0\n\
         12  openat(AT_FDCWD<{here}/notes>, \"../notes/a.md\", O_RDONLY|O_CLOEXEC) = 3<{here}/notes/a.md>\n\
         12  statx(AT_FDCWD<{here}>, \"missing\", AT_STATX_SYNC_AS_STAT, STATX_ALL, 0x7ffd) = -1 ENOENT (No such file)\n\
         13  openat(AT_FDCWD<{here}>, \"caf\\303\\251.txt\", O_RDONLY <unfinished ...>\n\
         13  <... openat resumed>) = 4\n\
         12  mkdir(\"{here}/target/tmp/x\", 0777) = 0\n\
         12  openat(AT_FDCWD<{here}>, \"target/tmp/x/out\", O_RDONLY) = 5\n\
         12  newfstatat(AT_FDCWD<{here}>, \"target/debug/deps\", 0x7ffc, 0) = 0\n\
         12  openat(AT_FDCWD<{here}>, \"notes\", O_RDONLY|O_CLOEXEC|O_DIRECTORY) = 7\n\
         12  openat(AT_FDCWD<{here}>, \"/etc/hosts\", O_RDONLY) = 6\n"
    );

    assert_eq!(
        paths_read(&trace, &checkout, Path::new("/")),
        paths(&[
            "target/debug/astral",
            "notes/a.md",
            "missing",
            "café.txt",
            "target/debug/deps",
            "notes/",
        ])
    );
}

#[test]
fn a_record_holds_until_a_file_a_listed_folder_or_a_gap_changes() {
    let (root, checkout) = checkout("record");
    let kept = record(
        &checkout,
        &paths(&[
            "notes/",
            "notes/a.md",
            "notes/known.md",
            "missing",
            ".git/HEAD",
        ]),
    );
    assert!(kept.contains("blob notes/known.md\n"));
    assert!(kept.contains("tree .git/HEAD\n"));
    assert_eq!(changed(&checkout, &kept), None);

    std::fs::write(root.join("missing"), "here").expect("a file");
    assert_eq!(changed(&checkout, &kept).as_deref(), Some("missing"));
    std::fs::remove_file(root.join("missing")).expect("a file");

    std::fs::write(root.join("notes/b.md"), "").expect("a file");
    assert_eq!(changed(&checkout, &kept).as_deref(), Some("notes/"));
    std::fs::remove_file(root.join("notes/b.md")).expect("a file");

    std::fs::write(root.join("notes/a.md"), "two").expect("a file");
    assert_eq!(changed(&checkout, &kept).as_deref(), Some("notes/a.md"));
}

#[test]
fn a_folder_that_was_only_looked_up_may_get_new_files() {
    let (root, checkout) = checkout("looked-up");
    let kept = record(&checkout, &paths(&["notes"]));

    std::fs::write(root.join("notes/b.md"), "").expect("a file");
    assert_eq!(changed(&checkout, &kept), None);

    std::fs::remove_dir_all(root.join("notes")).expect("a folder");
    assert_eq!(changed(&checkout, &kept).as_deref(), Some("notes"));
}

#[test]
fn a_test_that_gets_slow_is_named_on_its_first_run() {
    let before = "4000 4100 3900\tcore steady\n900 1000 1100\tcore planted\n";
    let found = report(
        "passed 4200 core steady\npassed 6000 core planted\nagrees 5000 core fresh\npassed 20 core quick\nknown 0 core skipped\nwrong 30 core missed\nbecause 0 notes/\nbecause 0 a.md\nbecause 0 a.md\n",
        before,
    );

    assert_eq!((found.known, found.ran, found.agreed), (1, 5, 1));
    assert_eq!(found.wrong, ["core missed"]);
    assert_eq!(
        found.reasons,
        [("a.md".to_owned(), 2), ("notes/".to_owned(), 1)]
    );
    assert_eq!(
        found.slower,
        [
            "core planted: 6000 ms, usually 1000 ms",
            "core fresh: 5000 ms, new"
        ]
    );
    assert!(found.times.contains("900 1000 1100 6000\tcore planted\n"));
}

#[test]
fn known_tests_stay_out_and_slow_ones_start_first() {
    let known = BTreeMap::from([
        (
            "astral-core::core".to_owned(),
            paths(&["cache::reads", "cache::writes"]),
        ),
        ("astral-lua".to_owned(), BTreeSet::new()),
    ]);
    let written = configuration(
        &known,
        "90000 95000\tmain two_in_order::seed_1\n4000\tcore loads\n20\tcore quick\n",
    );
    let parsed: toml::Table = written.parse().expect("toml");
    let profile = &parsed["profile"]["default"];

    assert_eq!(
        profile["default-filter"].as_str(),
        Some(
            "not ((binary_id(=astral-core::core) & (test(=cache::reads) | test(=cache::writes))))"
        )
    );

    let order: Vec<(&str, i64)> = profile["overrides"]
        .as_array()
        .expect("overrides")
        .iter()
        .map(|entry| {
            (
                entry["filter"].as_str().expect("filter"),
                entry["priority"].as_integer().expect("priority"),
            )
        })
        .collect();

    assert_eq!(
        order,
        [("test(=two_in_order::seed_1)", 100), ("test(=loads)", 25)]
    );
    assert_eq!(configuration(&BTreeMap::new(), ""), "");
}

#[test]
fn programs_come_from_the_list_nextest_prints() {
    let listed =
        r#"{"rust-binaries":{"astral-start::remembered":{"binary-path":"/target/remembered-1"}}}"#;
    let found = programs(listed).expect("programs");

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "astral-start::remembered");
    assert_eq!(found[0].path, PathBuf::from("/target/remembered-1"));
    assert!(programs("no json").is_err());
}
