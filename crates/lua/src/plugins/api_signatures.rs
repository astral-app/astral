use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;

pub use astral_lint::signatures::{Param, Signature, parse};

const LIBRARY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/astral.lua.z"));

pub fn library() -> &'static [Signature] {
    static PARSED: OnceLock<Vec<Signature>> = OnceLock::new();

    PARSED.get_or_init(|| {
        let mut text = String::new();

        if let Err(error) = ZlibDecoder::new(LIBRARY).read_to_string(&mut text) {
            eprintln!("Failed to unpack the API signatures: {error}");
        }

        parse(&text)
    })
}
