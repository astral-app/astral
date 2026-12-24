const TWO_ALIASES_NAMING_EACH_OTHER: &str = "$alias first = second +
$alias second = first +
return first 1";

const DOUBLING: usize = 40;

fn failure(source: &str) -> String {
    match astral_pluto::compile(source.as_bytes(), "=aliases") {
        Ok(_) => "compiled".to_owned(),
        Err(error) => error.to_string(),
    }
}

#[test]
fn aliases_naming_each_other_fail_instead_of_filling_memory() {
    let message = failure(TWO_ALIASES_NAMING_EACH_OTHER);

    assert!(
        message.contains("aliases expand to too much code"),
        "{message}"
    );
}

#[test]
fn aliases_doubling_each_other_fail_instead_of_filling_memory() {
    let mut source = String::from("$alias a0 = 1 +\n");

    for step in 1..DOUBLING {
        source.push_str(&format!("$alias a{step} = a{} a{}\n", step - 1, step - 1));
    }

    source.push_str(&format!("return a{} 1", DOUBLING - 1));
    let message = failure(&source);

    assert!(
        message.contains("aliases expand to too much code"),
        "{message}"
    );
}

#[test]
fn an_alias_and_a_call_still_expand() {
    let source = "$alias double(value) = value + value\n$alias one = 1\nreturn double(one)";

    assert_eq!(failure(source), "compiled");
}
