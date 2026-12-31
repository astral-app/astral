use astral_core::app::toast_style::{Palette, duration_for, palette_from};
use astral_core::app::toasts::{Kept, Waiting};
use serde_json::json;

#[test]
fn messages_wait_in_order_and_are_updated_in_place() {
    let mut waiting = Waiting::new();
    assert_eq!(waiting.keep(1, &json!({"title": "first"})), Kept::Added);
    assert_eq!(waiting.keep(2, &json!({"title": "second"})), Kept::Added);
    assert_eq!(waiting.keep(1, &json!({"title": "newer"})), Kept::Updated);
    assert_eq!(waiting.first(), Some((1, json!({"title": "newer"}))));

    assert!(waiting.forget(1));
    assert!(!waiting.forget(1));
    assert_eq!(waiting.first(), Some((2, json!({"title": "second"}))));
}

#[test]
fn only_so_many_messages_wait() {
    let mut waiting = Waiting::new();
    let kept = (0..40)
        .filter(|toast| waiting.keep(*toast, &json!({})) == Kept::Added)
        .count();

    assert_eq!(kept, 16);
}

#[test]
fn messages_take_the_colors_under_them_unless_the_text_would_vanish() {
    let light = palette_from(0xFFFF_FFFF, 0xFF06_0607);
    assert_eq!(light.title, 0xFF06_0607);
    assert_eq!(light.card >> 24, 0xF2);
    assert!(light.card & 0xFF > 0xC0);

    assert_eq!(palette_from(0xFF80_8080, 0xFF90_9090), Palette::DARK);
}

#[test]
fn a_message_stays_until_it_can_be_read() {
    let japanese = "一部のサーバーを既読にできませんでした。しばらくしてからもう一度お試しください";

    assert_eq!(duration_for("Saved"), 5000);
    assert!((9000..=10_000).contains(&duration_for(japanese)));
    assert_eq!(duration_for(&"long ".repeat(400)), 15_000);
}
