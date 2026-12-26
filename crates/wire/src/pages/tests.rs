use super::category::is_settings_row_identifier;
use super::*;

#[test]
fn settings_category_does_not_create_an_unconfigured_fallback() {
    assert!(State::new().category_rows.is_empty());
}

#[test]
fn settings_category_accepts_other_root_rows_but_skips_its_own_row() {
    assert!(is_settings_row_identifier(ANCHOR));
    assert!(is_settings_row_identifier(b"settings.row.profile"));
    assert!(!is_settings_row_identifier(b"settings.row.astral"));
    assert!(!is_settings_row_identifier(b"settings.row.astral.plugins"));
    assert!(!is_settings_row_identifier(b"settings.profile"));
}
