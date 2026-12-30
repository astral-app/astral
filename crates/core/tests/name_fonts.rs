use std::cell::RefCell;
use std::path::PathBuf;

use astral_core::app::name_fonts::{FONTS, collect, downloaded};

const FONT: &[u8] = include_bytes!("../../../apps/web/public/discord-fonts/ggsans-Normal.woff2");
const TRUETYPE: [u8; 4] = [0, 1, 0, 0];

fn empty_state(name: &str) -> PathBuf {
    let state = std::env::temp_dir().join(format!("astral-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    std::fs::create_dir_all(&state).unwrap();
    state
}

#[test]
fn a_name_font_is_downloaded_once_and_found_by_discords_file_name() {
    let state = empty_state("name-fonts");
    let asked = RefCell::new(Vec::new());
    let fetch = |url: &str| {
        asked.borrow_mut().push(url.to_owned());
        Some(FONT.to_vec())
    };

    assert_eq!(downloaded(&state, "sakura-400-normal.ttf"), None);
    assert!(collect(&state, fetch));
    assert_eq!(asked.borrow().len(), FONTS.len());
    assert_eq!(
        asked.borrow()[0],
        "https://discord.com/assets/33d4f12a85e1f736.woff2"
    );

    for (file, _) in FONTS {
        let font = std::fs::read(downloaded(&state, file).unwrap()).unwrap();
        assert!(font.starts_with(&TRUETYPE), "{file} is not a TrueType font");
    }

    assert!(collect(&state, fetch));
    assert_eq!(asked.borrow().len(), FONTS.len());
    assert_eq!(downloaded(&state, "notosans-400-normal.ttf"), None);
    std::fs::remove_dir_all(state).unwrap();
}

#[test]
fn a_name_font_that_fails_is_left_out_and_asked_for_again() {
    let state = empty_state("missing-name-fonts");

    assert!(!collect(&state, |_| None));
    assert!(!collect(&state, |_| Some(b"not a font".to_vec())));
    assert_eq!(downloaded(&state, "journal-700-bold.ttf"), None);

    let only_journal = |url: &str| url.contains("aa59ae54ce7e540a").then(|| FONT.to_vec());
    assert!(collect(&state, only_journal));
    assert!(downloaded(&state, "journal-700-bold.ttf").is_some());
    assert_eq!(downloaded(&state, "sakura-400-normal.ttf"), None);

    assert!(collect(&state, |_| Some(FONT.to_vec())));
    assert!(downloaded(&state, "sakura-400-normal.ttf").is_some());
    std::fs::remove_dir_all(state).unwrap();
}
