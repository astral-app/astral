use astral_lint::hot_path::findings;

#[test]
fn storage_inside_a_decorator_is_flagged() {
    let source = "local fn badge(node)\n\treturn astral.json.decode(node.text)\nend\n\nastral.ui.decorate(astral.Target.MessageAuthor, fn(author)\n\tlocal saved = astral.storage.get(author.id)\n\treturn saved\nend)\nastral.ui.patch({ id = \"x\" }, badge)\n";
    let found: Vec<(usize, String, String)> = findings(source)
        .into_iter()
        .map(|finding| (finding.line, finding.call, finding.registrar))
        .collect();

    assert_eq!(
        found,
        [
            (
                6,
                "astral.storage.get".to_owned(),
                "astral.ui.decorate".to_owned()
            ),
            (
                2,
                "astral.json.decode".to_owned(),
                "astral.ui.patch".to_owned()
            ),
        ]
    );
}

#[test]
fn work_outside_hot_callbacks_and_in_later_callbacks_is_fine() {
    let source = "local saved = astral.storage.get(\"x\")\nastral.ui.decorate(astral.Target.MessageAuthor, fn(author)\n\tastral.time.after(10, fn()\n\t\tastral.storage.set(\"y\", 1)\n\tend)\n\treturn saved\nend)\n";

    assert!(findings(source).is_empty());
}
