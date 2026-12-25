use astral_lint::lint::ApiEntries;

const LEVELS: [usize; 4] = [60, 199, 900, 5000];

#[test]
fn code_of_any_depth_gets_diagnostics() {
    for [before, opening, middle, closing] in [
        ["return ", "(", "1", ")"],
        ["return ", "{ a = ", "1", "}"],
        ["return ", "f(", "1", ")"],
        ["return ", "a + ", "a", ""],
        ["return a", ".b", "", ""],
        ["return a", ":b()", "", ""],
        ["return ", "function() return ", "1", " end"],
        ["local a = ", "if b then c else ", "1", ""],
        ["", "do ", "", " end"],
        ["", "if a then ", "", " end"],
        ["", "function f() ", "", " end"],
    ] {
        for levels in LEVELS {
            println!("{opening} {levels}");
            let source = [
                before,
                &opening.repeat(levels),
                middle,
                &closing.repeat(levels),
            ]
            .concat();
            astral_lsp::diagnostics(
                &source,
                &ApiEntries::new([]),
                |_| None,
                &astral_lsp::infer::alone,
            );
        }
    }
}
