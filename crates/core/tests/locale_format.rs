use astral_core::support::locale_format::{
    DateLength, DayClock, format_date, format_number, plural_category,
};

const NEW_YEAR_2026_NOON_UTC: i64 = 1_767_268_800_000;

#[test]
fn english_has_one_and_other() {
    assert_eq!(plural_category("en-US", 1.0), "one");
    assert_eq!(plural_category("en-US", 2.0), "other");
    assert_eq!(plural_category("en-US", 0.0), "other");
}

#[test]
fn polish_and_arabic_use_their_own_categories() {
    assert_eq!(plural_category("pl", 3.0), "few");
    assert_eq!(plural_category("pl", 5.0), "many");
    assert_eq!(plural_category("ar", 0.0), "zero");
    assert_eq!(plural_category("ar", 2.0), "two");
}

#[test]
fn unknown_locales_fall_back_without_failing() {
    assert_eq!(plural_category("not a locale", 1.0), "one");
    assert_eq!(plural_category("en-US", f64::NAN), "other");
}

#[test]
fn numbers_group_by_locale() {
    assert_eq!(
        format_number("en-US", 1_234_567.0, None).as_deref(),
        Some("1,234,567")
    );
    assert_eq!(
        format_number("de", 1234.5, Some(2)).as_deref(),
        Some("1.234,50")
    );
    assert_eq!(
        format_number("en-US", 0.12345, None).as_deref(),
        Some("0.123")
    );
    assert_eq!(format_number("en-US", f64::INFINITY, None), None);
}

#[test]
fn dates_follow_the_locale() {
    let english = format_date(
        "en-US",
        NEW_YEAR_2026_NOON_UTC,
        DateLength::Long,
        false,
        None,
    )
    .expect("formats");
    let german =
        format_date("de", NEW_YEAR_2026_NOON_UTC, DateLength::Long, false, None).expect("formats");

    assert!(english.contains("2026"), "{english}");
    assert!(english.contains("January"), "{english}");
    assert!(german.contains("Januar"), "{german}");
}

#[test]
fn dates_with_time_include_the_minutes() {
    let text = format_date(
        "en-US",
        NEW_YEAR_2026_NOON_UTC,
        DateLength::Short,
        true,
        None,
    )
    .expect("formats");

    assert!(text.contains(':'), "{text}");
}

#[test]
fn times_follow_the_phones_clock_setting() {
    let written = |tag, clock| {
        format_date(
            tag,
            NEW_YEAR_2026_NOON_UTC,
            DateLength::Short,
            true,
            Some(clock),
        )
        .expect("formats")
        .to_uppercase()
    };

    let has_half = |text: &str| text.contains("AM") || text.contains("PM");

    assert!(!has_half(&written("en-US", DayClock::TwentyFourHours)));
    assert!(has_half(&written("en-US", DayClock::TwelveHours)));
    assert!(!has_half(&written("de", DayClock::TwentyFourHours)));
    assert!(has_half(&written("de", DayClock::TwelveHours)));
}
