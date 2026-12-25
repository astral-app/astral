use astral_lint::syntax::{concrete, parse, print};

const CASES: &str = include_str!("syntax/accepted.pluto");

fn cases() -> impl Iterator<Item = &'static str> {
    CASES.split("=====\n")
}

fn compile(source: &str) -> Result<Vec<u8>, String> {
    let mut long = String::new();
    let mut from = 0;
    for token in concrete::tokens(source) {
        if &source[token.start..token.end] == "fn" {
            long.push_str(&source[from..token.start]);
            long.push_str("function");
            from = token.end;
        }
    }
    long.push_str(&source[from..]);
    astral_pluto::compile(long.as_bytes(), "@case").map_err(|e| e.to_string())
}

fn problem_of(source: &str) -> Option<String> {
    if let Err(error) = compile(source) {
        return Some(format!("the compiler refuses it: {error}"));
    }

    let tree = concrete::parse(source);

    if let Some([start, end]) = concrete::errors(source).first() {
        let line = source[..*start].matches('\n').count() + 1;
        return Some(format!(
            "the editor can't read '{}' on line {line}: {}",
            &source[*start..*end],
            tree.root_node().to_sexp()
        ));
    }

    match parse(source) {
        Err(error) => Some(format!("the flow editor can't read it: {error}")),
        Ok(block) => {
            let printed = print(&block, None);

            compile(&printed)
                .err()
                .map(|error| format!("the flow editor breaks it: {error}\n{printed}"))
        }
    }
}

#[test]
fn every_reader_accepts_what_the_compiler_accepts() {
    let problems: Vec<String> = cases()
        .filter_map(|case| Some(format!("{case}\n{}", problem_of(case)?)))
        .collect();

    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}
