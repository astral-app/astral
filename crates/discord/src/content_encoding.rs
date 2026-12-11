use std::io::Read;

pub const ACCEPTED: &str = "zstd, br, gzip";

fn read_limited(mut reader: impl Read, limit: u64) -> Result<(Vec<u8>, bool), String> {
    let mut body = Vec::new();
    reader
        .by_ref()
        .take(limit + 1)
        .read_to_end(&mut body)
        .map_err(|error| error.to_string())?;
    let too_large = body.len() as u64 > limit;

    if too_large {
        body.clear();
    }

    Ok((body, too_large))
}

pub fn decodes(encoding: &str) -> bool {
    matches!(
        encoding.trim().to_ascii_lowercase().as_str(),
        "gzip" | "x-gzip" | "br" | "zstd" | "identity" | ""
    )
}

pub fn decode(encoding: &str, body: &[u8], limit: u64) -> Result<(Vec<u8>, bool), String> {
    match encoding.trim().to_ascii_lowercase().as_str() {
        "gzip" | "x-gzip" => read_limited(flate2::read::GzDecoder::new(body), limit),
        "br" => read_limited(brotli_decompressor::Decompressor::new(body, 4096), limit),
        "zstd" => read_limited(
            zstd::stream::read::Decoder::new(body).map_err(|error| error.to_string())?,
            limit,
        ),
        "identity" | "" => read_limited(body, limit),
        other => Err(format!("unsupported content encoding {other}")),
    }
}
