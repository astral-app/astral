use astral_core::app::recovery::safe_starting;
use astral_core::settings::pages::everywhere::open_shortcut;

#[test]
fn the_icon_choice_asks_for_a_start_without_plugins() {
    assert!(!safe_starting());
    assert!(!open_shortcut("astral/unknown"));
    assert!(!safe_starting());
    assert!(open_shortcut("astral/safe-start"));
    assert!(safe_starting());
}
