use astral_lint::hot_path::{findings, findings_with, further_problems};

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

#[test]
fn cached_reads_below_a_helper_are_only_reported_in_the_editor() {
    let source = "local cache = nil
local fn load()
	if cache then
		return cache
	end
	cache = astral.storage.get('names')
	return cache
end
astral.ui.insert({ id = 'x' }, fn(node)
	return { text = load() }
end)
";

    assert_eq!(findings(source), []);

    let further = further_problems(source, &|_| None);
    assert_eq!(further.len(), 1);
    assert_eq!(further[0].line, 6);
    assert_eq!(
        further[0].message,
        "astral.storage.get can run on a redraw inside astral.ui.insert, through load; make sure it runs only once"
    );
}

#[test]
fn slow_calls_in_a_module_are_reported_where_the_module_is_called() {
    let source = "local names = require('lib.names')
astral.ui.decorate({ id = 'x' }, fn(node)
	return { text = names.of(node.author_id) }
end)
";
    let modules = |name: &str| {
        (name == "lib.names")
            .then(|| "return { of = fn(id) return astral.storage.get(id) end }\n".to_owned())
    };
    let found = findings_with(source, &modules);

    assert_eq!(findings(source), []);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 3);
}
