#[test]
fn the_studio_types_match_the_rust_ones() {
    astral_tools_checks::studio_types::check().unwrap();
}
