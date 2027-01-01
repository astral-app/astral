use astral_tools_checks::mutants::{read_list, switch};
use serde_json::json;

const SOURCE: &str = r#"const fn fixed() -> u32 { 4 }

pub fn sum(left: u32, right: u32) -> u32 {
    fn half(number: u32) -> u32 { number / 2 }

    half(left + right)
}

pub fn names() -> impl Iterator<Item = u32> {
    (0..fixed()).map(|number| number + 1)
}

trait Named {
    fn name(&self) -> String {
        "ä!".to_owned() + "b"
    }
}
"#;

fn mutant(
    name: &str,
    line: usize,
    columns: (usize, usize),
    replacement: &str,
) -> serde_json::Value {
    json!({
        "name": name,
        "file": "src/lib.rs",
        "span": {
            "start": { "line": line, "column": columns.0 },
            "end": { "line": line, "column": columns.1 },
        },
        "replacement": replacement,
    })
}

#[test]
fn each_function_holds_a_copy_for_each_of_its_mistakes() {
    let list = json!([
        mutant("fixed", 1, (27, 28), "0"),
        mutant("half", 4, (42, 43), "*"),
        mutant("sum", 6, (15, 16), "-"),
        mutant("names", 10, (39, 40), "-"),
        mutant("name", 15, (25, 26), "-"),
    ]);
    let mutants = read_list(&list.to_string()).unwrap();
    let all: Vec<_> = mutants.iter().collect();
    let switched = switch(SOURCE, &all).unwrap();
    let held: Vec<&[u32]> = switched
        .functions
        .iter()
        .map(|function| function.ids.as_slice())
        .collect();
    assert_eq!(held, [&[2, 3][..], &[5]], "no constant or opaque functions");
    assert!(switched.text.contains("active(2, 3)"), "{}", switched.text);
    assert!(
        switched.text.contains("{ number * 2 }"),
        "{}",
        switched.text
    );
    assert!(
        switched.text.contains("half(left - right)"),
        "{}",
        switched.text
    );
    assert!(
        switched.text.contains("\"ä!\".to_owned() - \"b\""),
        "{}",
        switched.text
    );
    assert!(switched.text.ends_with("} }\n}\n"), "{}", switched.text);

    let lines: Vec<&str> = switched.text.lines().collect();

    for copy in &switched.copies {
        let copy_text = lines[copy.first_line - 1..copy.last_line].join("\n");
        assert!(
            copy_text.contains(&format!("{} =>", copy.ids[0])),
            "{copy_text}"
        );
    }

    let nothing = switch(SOURCE, &[]).unwrap();
    assert_eq!(nothing.text, SOURCE);
}
