use std::io::Write;

use astral_core::network::content_encoding::{decode, decodes};

const TEXT: &[u8] = b"astral says hello, astral says hello";
const BROTLI: [u8; 25] = [
    0x1f, 0x23, 0x00, 0xf8, 0x05, 0x9c, 0x70, 0xa4, 0xb1, 0xce, 0xa3, 0x76, 0x79, 0x29, 0x33, 0x50,
    0x89, 0xa0, 0xd2, 0xf0, 0x46, 0x23, 0x6f, 0x68, 0x10,
];

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn decodes_gzip_brotli_and_zstd() {
    assert_eq!(
        decode("gzip", &gzip(TEXT), 1024).unwrap(),
        (TEXT.to_vec(), false)
    );
    assert_eq!(decode("br", &BROTLI, 1024).unwrap(), (TEXT.to_vec(), false));
    let zstd = zstd::encode_all(TEXT, 3).unwrap();
    assert_eq!(decode("zstd", &zstd, 1024).unwrap(), (TEXT.to_vec(), false));
    assert_eq!(decode("", TEXT, 1024).unwrap(), (TEXT.to_vec(), false));
}

#[test]
fn decoded_bodies_respect_the_limit() {
    let big = vec![b'a'; 100_000];
    assert_eq!(
        decode("gzip", &gzip(&big), 1000).unwrap(),
        (Vec::new(), true)
    );
    assert!(decode("compress", TEXT, 1024).is_err());
    assert!(!decodes("compress"));
    assert!(decodes(" GZIP "));
}

