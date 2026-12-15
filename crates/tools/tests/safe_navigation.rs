use astral_lint::safe_navigation::{fix, nil_fallbacks, rewrites};

#[test]
fn a_guarded_field_read_becomes_safe_navigation() {
    let source = "local name = user and user.name\nif entry.author and entry.author.id then end\nreturn a and a.b or c\ncall(x and x.y, 2)\n";

    assert_eq!(
        fix(source),
        "local name = user?.name\nif entry.author?.id then end\nreturn a?.b or c\ncall(x?.y, 2)\n"
    );
}

#[test]
fn calls_deeper_chains_and_operators_are_left_alone() {
    let source = "local a1 = a and a.b()\nlocal a2 = a and a.b.c\nlocal a3 = a and a.b > 0\nlocal a4 = not a and a.b\nlocal a5 = a and a:b()\nlocal a6 = a and b.c\nlocal a7 = x .. a and a.b\nlocal a8 = a and a.b == 1\nlocal a9 = \"a and a.b\"\n";

    assert_eq!(fix(source), source);
}

#[test]
fn a_chained_guard_rewrites_only_its_first_step() {
    let source = "local id = a and a.b and a.b.c\n";

    assert_eq!(rewrites(source).len(), 1);
    assert_eq!(fix(source), "local id = a?.b and a.b.c\n");
}

#[test]
fn a_nil_check_fallback_is_reported() {
    assert_eq!(
        nil_fallbacks("local x = value ~= nil and value or 3\nlocal y = v != nil and v or 1\n"),
        vec![1, 2]
    );
}
