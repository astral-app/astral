mod support;

use std::panic::catch_unwind;

use support::table;

const TABLE: &str = include_str!("cases.txt");

#[test]
fn every_case_matches_its_boxes() {
    let cases = table::read(TABLE);
    assert_eq!(Some(table::heading(&cases).as_str()), TABLE.lines().next());

    let differences: Vec<String> = cases
        .iter()
        .flat_map(|case| {
            catch_unwind(|| case.differences())
                .unwrap_or_else(|_| vec![format!("{} panicked", case.name)])
        })
        .collect();

    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
