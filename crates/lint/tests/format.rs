use astral_lint::format::format;

#[test]
fn a_defer_block_is_indented_like_any_other() {
    let source = "local fn save()\n\tdefer\n\t\tclose()\n\tend\n\tif on then\n\t\tdefer print(1) end\n\tend\n\tlocal v = try load(1)\n\treturn v\nend\n\nlocal defer = 1\nprint(defer)\ndefer = 2\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);
}
