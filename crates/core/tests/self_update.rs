use astral_core::settings::pages::self_update::{
    Offer, described_offer, installed_part, matches_offer, pieces,
};
use serde_json::json;

const EMPTY_HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn description(version: &str, size: u64) -> Vec<u8> {
    json!({"version": version, "foundation": "f1", "size": size, "sha256": EMPTY_HASH})
        .to_string()
        .into_bytes()
}

#[test]
fn only_an_app_with_a_separate_part_can_update_it() {
    let facts = |part| json!({"install": {"build": "full", "part": part}});
    let part =
        installed_part(&facts(json!({"foundation": "f1", "silent": true}))).expect("installed");

    assert_eq!(part.foundation, "f1");
    assert!(part.silent);
    assert_eq!(installed_part(&facts(json!(null))), None);
    assert_eq!(installed_part(&facts(json!({"foundation": ""}))), None);
    assert_eq!(installed_part(&json!({})), None);
}

#[test]
fn a_description_counts_only_for_the_wanted_version() {
    let offer = described_offer(&description("0.90.0", 7), "0.90.0").expect("offer");
    assert_eq!((offer.size, offer.foundation.as_str()), (7, "f1"));

    assert_eq!(
        described_offer(&description("0.89.0", 7), "0.90.0"),
        None
    );
    assert_eq!(
        described_offer(&description("0.90.0", 0), "0.90.0"),
        None
    );
    assert_eq!(
        described_offer(&description("0.90.0", u64::MAX), "0.90.0"),
        None
    );
    assert_eq!(described_offer(b"Not Found", "0.90.0"), None);
}

#[test]
fn a_changed_download_is_refused() {
    let offer = Offer {
        version: "0.90.0".into(),
        foundation: "f1".into(),
        size: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
    };

    assert!(matches_offer(b"abc", &offer));
    assert!(!matches_offer(b"abd", &offer));
    assert!(!matches_offer(b"abcd", &offer));
}

#[test]
fn pieces_cover_the_download_without_gaps() {
    let size = (9 << 20) + 5;
    let found: Vec<_> = pieces(size).collect();

    assert_eq!(found.first().expect("first").start, 0);
    assert_eq!(found.last().expect("last").end, size);
    assert!(found.windows(2).all(|pair| pair[0].end == pair[1].start));
}
