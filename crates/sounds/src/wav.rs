use crate::synth::RATE;

const HEADER: usize = 44;
const MAKER: &[u8] = b"INFOISFT\x08\0\0\0astral\0\0";
const SAMPLE_BYTES: usize = 2;
const PCM: u16 = 1;
const CHANNELS: u16 = 1;

fn chunk(file: &mut Vec<u8>, name: &[u8], length: usize) {
    file.extend_from_slice(name);
    file.extend_from_slice(&(length as u32).to_le_bytes());
}

pub fn file(samples: &[f32]) -> Vec<u8> {
    let data = samples.len() * SAMPLE_BYTES;
    let mut file = Vec::with_capacity(HEADER + data + 8 + MAKER.len());

    chunk(&mut file, b"RIFF", HEADER + data + MAKER.len());
    file.extend_from_slice(b"WAVE");
    chunk(&mut file, b"fmt ", 16);
    file.extend_from_slice(&PCM.to_le_bytes());
    file.extend_from_slice(&CHANNELS.to_le_bytes());
    file.extend_from_slice(&(RATE as u32).to_le_bytes());
    file.extend_from_slice(&((RATE * SAMPLE_BYTES) as u32).to_le_bytes());
    file.extend_from_slice(&(SAMPLE_BYTES as u16).to_le_bytes());
    file.extend_from_slice(&(SAMPLE_BYTES as u16 * 8).to_le_bytes());
    chunk(&mut file, b"data", data);

    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;

        file.extend_from_slice(&value.to_le_bytes());
    }

    chunk(&mut file, b"LIST", MAKER.len());
    file.extend_from_slice(MAKER);

    file
}
