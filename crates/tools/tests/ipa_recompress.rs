use std::path::PathBuf;

use crate::support;

use astral_tools::ipa_recompress::recompress;
use support::{read_zip, temporary};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MODE: u32 = 0o755;

fn varied(length: usize) -> Vec<u8> {
    let mut state = 7_u32;

    (0..length)
        .map(|index| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if index % 5 == 0 {
                (state >> 24) as u8 & 0x1f
            } else {
                (index / 64) as u8
            }
        })
        .collect()
}

fn write(path: &PathBuf, entries: &[(&str, Vec<u8>, CompressionMethod)]) {
    let mut writer = ZipWriter::new(std::fs::File::create(path).expect("zip"));

    for (name, data, method) in entries {
        let options = SimpleFileOptions::default()
            .compression_method(*method)
            .unix_permissions(MODE);
        writer.start_file(*name, options).expect("entry");
        std::io::Write::write_all(&mut writer, data).expect("data");
    }

    writer.finish().expect("finish");
}

#[test]
fn recompressing_shrinks_an_ipa_and_changes_no_file() {
    let directory = temporary("recompress");
    let ipa = directory.0.join("discord.ipa");
    write(
        &ipa,
        &[
            (
                "Payload/Discord.app/Discord",
                varied(600_000),
                CompressionMethod::Deflated,
            ),
            (
                "Payload/Discord.app/Ünicode.txt",
                varied(90_000),
                CompressionMethod::Deflated,
            ),
            (
                "Payload/Discord.app/Info.plist",
                b"small".to_vec(),
                CompressionMethod::Deflated,
            ),
            (
                "Payload/Discord.app/movie.mp4",
                varied(20_000),
                CompressionMethod::Stored,
            ),
        ],
    );
    let before = read_zip(&ipa);
    let sizes = recompress(&ipa).expect("recompressed");

    assert!(sizes.after < sizes.before, "{sizes:?}");
    assert_eq!(read_zip(&ipa), before);

    let mut archive = ZipArchive::new(std::fs::File::open(&ipa).expect("ipa")).expect("archive");
    let mut described = Vec::new();

    for index in 0..archive.len() {
        let entry = archive.by_index(index).expect("entry");
        assert_eq!(entry.unix_mode().map(|mode| mode & 0o777), Some(MODE));
        described.push((
            entry.name().expect("name").into_owned(),
            entry.compression(),
        ));
    }

    assert_eq!(described.len(), 4);
    assert_eq!(described[0].0, "Payload/Discord.app/Discord");
    assert_eq!(described[0].1, CompressionMethod::Deflated);
    assert_eq!(described[3].1, CompressionMethod::Stored);
}
