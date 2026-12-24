use astral_core::app::signer_news::{News, current, parse};

const SHIPPED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/release/signer-news.toml"
);

const DATE_LENGTH: usize = "2026-12-24".len();

fn shipped() -> Vec<News> {
    parse(&std::fs::read(SHIPPED).expect("signer-news.toml"))
}

#[test]
fn every_entry_is_dated_and_links_to_its_source() {
    let contents = std::fs::read(SHIPPED).expect("signer-news.toml");
    let written: toml::Table = toml::from_slice(&contents).expect("TOML");
    let news = parse(&contents);
    assert_eq!(news.len(), written["entries"].as_array().unwrap().len());

    for entry in news {
        assert_eq!(entry.from.len(), DATE_LENGTH, "{}", entry.tool);
        assert_eq!(entry.until.len(), DATE_LENGTH, "{}", entry.tool);
        assert!(entry.from < entry.until, "{}", entry.tool);
        assert!(!entry.shown.is_empty() && !entry.meaning.is_empty());
    }
}

#[test]
fn news_reaches_its_own_signer_until_it_expires() {
    let news = [News {
        until: "2027-01-15".to_owned(),
        from: "2026-12-20".to_owned(),
        tool: "sidestore".to_owned(),
        ..shipped().swap_remove(0)
    }];
    let seen = |signing: &str, today: &str| current(&news, signing, today).is_some();
    assert!(seen("Development · SideStore", "2026-12-20"));
    assert!(seen("Development · SideStore", "2027-01-15"));
    assert!(!seen("Development · SideStore", "2027-01-16"));
    assert!(!seen("Development · SideStore", "2026-12-19"));
    assert!(!seen("Development · Feather", "2026-12-24"));
}

#[test]
fn a_broken_or_unsafe_file_shows_nothing() {
    assert!(parse(b"not toml").is_empty());
    let unsafe_link = std::fs::read_to_string(SHIPPED)
        .unwrap()
        .replace("https://", "discord://");
    assert!(parse(unsafe_link.as_bytes()).is_empty());
}
