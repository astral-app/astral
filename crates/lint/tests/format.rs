use astral_lint::format::format;

#[test]
fn a_defer_block_is_indented_like_any_other() {
    let source = "local fn save()\n\tdefer\n\t\tclose()\n\tend\n\tif on then\n\t\tdefer print(1) end\n\tend\n\tlocal v = try load(1)\n\treturn v\nend\n\nlocal defer = 1\nprint(defer)\ndefer = 2\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);
}

#[test]
fn a_function_may_be_called_continue() {
    let source = "local token = astral.background.continue(\"Upload\", fn(kind, held)\n\tprint(kind, held)\nend)\n\nfor index = 1, 2 do\n\tcontinue\nend\n";

    assert_eq!(format(source), source);
}
