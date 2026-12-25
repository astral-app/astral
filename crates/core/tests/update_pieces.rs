use std::ops::Range;
use std::path::{Path, PathBuf};

use astral_core::app::ipa_pieces::{Origin, PIECE, Pieces};
use astral_core::app::ipa_recipe::{Failure, Plan};
use astral_core::settings::pages::rebuild::download;

const TOTAL: u64 = PIECE * 3 + 10;

fn spans(only: Range<u64>) -> Vec<Range<u64>> {
    std::iter::once(only).collect()
}

fn plan() -> Plan {
    Plan {
        spans: spans(100..100 + PIECE * 2 + 10),
        patch_spans: spans(0..PIECE),
        ..Plan::default()
    }
}

fn content(range: &Range<u64>) -> Vec<u8> {
    range
        .clone()
        .map(|position| (position % 251) as u8)
        .collect()
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("astral-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn started(folder: &Path) -> Pieces {
    let pieces = Pieces::in_folder(folder.join("this"));
    pieces.prepare().expect("folder");
    let mut left = 2;

    let failed = download(
        &plan(),
        &pieces,
        |_, range| {
            left -= 1;
            (left >= 0).then(|| content(range))
        },
        |_| true,
    );

    assert_eq!(failed.err(), Some(Failure::Download));
    assert_eq!(pieces.saved(&plan()), PIECE * 2);

    pieces
}

fn finish(pieces: &Pieces) -> (Vec<(Origin, Range<u64>)>, Vec<u64>) {
    let mut asked = Vec::new();
    let mut shown = Vec::new();

    let downloaded = download(
        &plan(),
        pieces,
        |origin, range| {
            asked.push((origin, range.clone()));
            Some(content(range))
        },
        |done| {
            shown.push(done);
            true
        },
    )
    .expect("downloaded");

    assert_eq!(downloaded.files[0].bytes.bytes(), content(&plan().spans[0]));
    assert_eq!(
        downloaded.patches[0].bytes.bytes(),
        content(&plan().patch_spans[0])
    );

    (asked, shown)
}

#[test]
fn an_update_goes_on_with_the_pieces_it_already_has() {
    let folder = folder("pieces-resumed");
    let pieces = started(&folder);
    let (asked, shown) = finish(&pieces);
    let rest = 100 + PIECE * 2;

    assert_eq!(
        asked,
        [
            (Origin::Release, rest..rest + 10),
            (Origin::Patches, 0..PIECE)
        ]
    );
    assert_eq!(shown, [PIECE * 2, PIECE * 2 + 10, TOTAL]);
    assert_eq!(finish(&pieces).0, []);

    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_piece_that_changed_on_disk_is_downloaded_again() {
    let folder = folder("pieces-damaged");
    let pieces = started(&folder);
    let saved = folder
        .join("this")
        .join(format!("release-100-{}", 100 + PIECE * 2 + 10));
    let mut bytes = std::fs::read(&saved).expect("saved");
    bytes[PIECE as usize + 5] ^= 1;
    std::fs::write(&saved, bytes).expect("damaged");

    assert_eq!(
        finish(&pieces).0.first(),
        Some(&(Origin::Release, 100 + PIECE..100 + PIECE * 2))
    );

    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn another_update_starts_without_the_pieces_of_the_last_one() {
    let folder = folder("pieces-other");
    let last = started(&folder);
    let other = Pieces::in_folder(folder.join("other"));
    other.prepare().expect("folder");

    assert_eq!(last.saved(&plan()), 0);
    assert_eq!(other.saved(&plan()), 0);

    let _ = std::fs::remove_dir_all(folder);
}
