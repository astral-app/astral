use std::io;

use zstd::stream::raw::{Decoder, InBuffer, Operation, OutBuffer};

use crate::zstd_blocks::Boundary;

const CHUNK: usize = 64 * 1024;

/// Reads Discord's compressed gateway stream and hands it on: in its own bytes until something changes, and in
/// unpacked blocks from then on, since later packed bytes refer to text Discord then never saw.
pub struct GatewayTranscoder {
    decoder: Decoder<'static>,
    chunk: Vec<u8>,
    sent: Boundary,
    changed: bool,
}

impl GatewayTranscoder {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            decoder: Decoder::new()?,
            chunk: vec![0; CHUNK],
            sent: Boundary::default(),
            changed: false,
        })
    }

    pub fn decode(&mut self, frame: &[u8]) -> io::Result<String> {
        let mut input = InBuffer::around(frame);
        let mut decoded = Vec::new();

        loop {
            let mut output = OutBuffer::around(&mut self.chunk[..]);
            self.decoder.run(&mut input, &mut output)?;
            let written = output.pos();
            decoded.extend_from_slice(&self.chunk[..written]);

            if input.pos() == frame.len() && written < CHUNK {
                return String::from_utf8(decoded).map_err(io::Error::other);
            }
        }
    }

    /// Whether Discord can have `frame` as the server sent it. Otherwise its text has to go through `write`.
    pub fn passes(&mut self, frame: &[u8]) -> bool {
        if self.changed {
            return false;
        }

        let after = self.sent.after(frame);
        self.changed = after.is_none();
        self.sent = after.unwrap_or(self.sent);

        after.is_some()
    }

    /// The bytes that give Discord a text the server did not send.
    pub fn write(&mut self, text: &str) -> Vec<u8> {
        self.changed = true;
        let (bytes, after) = self.sent.plain(text.as_bytes());
        self.sent = after;

        bytes
    }
}
