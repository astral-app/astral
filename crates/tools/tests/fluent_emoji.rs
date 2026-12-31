use astral_tools::fluent_emoji::{delays, kept, named};
use serde_json::json;

fn chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let length = u32::try_from(data.len()).unwrap().to_be_bytes();

    [&length, name.as_slice(), data, &[0; 4]].concat()
}

fn picture_shown_for(numerator: u16, parts: u16) -> Vec<u8> {
    let data = [
        [0; 20].as_slice(),
        &numerator.to_be_bytes(),
        &parts.to_be_bytes(),
        &[0; 2],
    ]
    .concat();

    chunk(b"fcTL", &data)
}

#[test]
fn an_original_is_found_by_its_skin_tone() {
    let waving = json!({
        "unicode": "1f44b",
        "unicodeSkintones": ["1f44b", "1f44b 1f3fb", "1f44b 1f3ff"],
    });

    assert_eq!(named(&waving, None).as_deref(), Some("1f44b"));
    assert_eq!(named(&waving, Some("Default")).as_deref(), Some("1f44b"));
    assert_eq!(
        named(&waving, Some("Dark")).as_deref(),
        Some("1f44b-1f3ff")
    );
    assert_eq!(named(&waving, Some("Medium")), None);
}

#[test]
fn the_times_of_every_picture_are_read() {
    let png = [
        b"\x89PNG\r\n\x1a\n".to_vec(),
        chunk(b"IHDR", b"fcTL and more"),
        picture_shown_for(21, 500),
        chunk(b"IDAT", &[1; 30]),
        picture_shown_for(5, 0),
        chunk(b"IEND", &[]),
    ]
    .concat();

    assert_eq!(delays(&png), [42, 50]);
    assert_eq!(delays(&png[..5]), []);
}

#[test]
fn half_the_pictures_stay_and_the_animation_lasts_as_long() {
    let all = [42; 5];
    let kept = kept(&all);

    assert_eq!(kept, [(0, 84), (2, 84), (4, 42)]);
    assert_eq!(
        kept.iter().map(|(_, shown)| shown).sum::<u32>(),
        all.iter().sum()
    );
}
