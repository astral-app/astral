use std::cell::RefCell;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use gif::{Encoder, Frame, Repeat};
use serde::{Deserialize, Serialize};

const QUANTIZE_SPEED: i32 = 10;
const CENTISECOND_MS: u32 = 10;

struct Recording {
    width: u16,
    height: u16,
    encoder: Encoder<Vec<u8>>,
}

thread_local! {
    static CLIP: RefCell<Option<Recording>> = const { RefCell::new(None) };
}

#[derive(Deserialize)]
pub struct ClipStart {
    width: u16,
    height: u16,
}

#[derive(Deserialize)]
pub struct ClipFrame {
    rgba: String,
    delay_ms: u32,
}

pub fn start(start: &ClipStart) -> Result<(), String> {
    let mut encoder = Encoder::new(Vec::new(), start.width, start.height, &[])
        .map_err(|error| format!("Failed to start the GIF: {error}"))?;
    encoder
        .set_repeat(Repeat::Infinite)
        .map_err(|error| format!("Failed to loop the GIF: {error}"))?;
    CLIP.with(|clip| {
        *clip.borrow_mut() = Some(Recording {
            width: start.width,
            height: start.height,
            encoder,
        });
    });
    Ok(())
}

pub fn frame(frame: &ClipFrame) -> Result<(), String> {
    let mut pixels = STANDARD
        .decode(&frame.rgba)
        .map_err(|error| format!("Failed to read a clip frame: {error}"))?;

    CLIP.with(|clip| {
        let mut clip = clip.borrow_mut();
        let recording = clip.as_mut().ok_or("No clip is recording")?;
        let expected = usize::from(recording.width) * usize::from(recording.height) * 4;

        if pixels.len() != expected {
            return Err(format!(
                "A clip frame holds {} bytes, not {expected}",
                pixels.len()
            ));
        }

        let mut gif_frame = Frame::from_rgba_speed(
            recording.width,
            recording.height,
            &mut pixels,
            QUANTIZE_SPEED,
        );
        gif_frame.delay =
            u16::try_from(frame.delay_ms.div_ceil(CENTISECOND_MS)).unwrap_or(u16::MAX);
        recording
            .encoder
            .write_frame(&gif_frame)
            .map_err(|error| format!("Failed to write a clip frame: {error}"))?;
        Ok(())
    })
}

#[derive(Debug, Serialize)]
pub struct Clip {
    gif: String,
}

pub fn finish() -> Result<Clip, String> {
    let recording = CLIP
        .with(|clip| clip.borrow_mut().take())
        .ok_or("No clip is recording")?;
    let bytes = recording
        .encoder
        .into_inner()
        .map_err(|error| format!("Failed to finish the GIF: {error}"))?;
    
    Ok(Clip {
        gif: STANDARD.encode(bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(red: u8) -> String {
        STANDARD.encode([red, 0, 0, 255].repeat(4 * 2))
    }

    #[test]
    fn frames_become_a_looping_gif() {
        start(&ClipStart {
            width: 4,
            height: 2,
        })
        .unwrap();
        frame(&ClipFrame {
            rgba: solid(255),
            delay_ms: 100,
        })
        .unwrap();
        frame(&ClipFrame {
            rgba: solid(0),
            delay_ms: 100,
        })
        .unwrap();
        let gif = STANDARD
            .decode(finish().unwrap().gif)
            .unwrap();

        let mut decoder = gif::DecodeOptions::new();
        decoder.set_color_output(gif::ColorOutput::RGBA);
        let mut reader = decoder.read_info(gif.as_slice()).unwrap();
        let mut reds = Vec::new();

        while let Some(read) = reader.read_next_frame().unwrap() {
            assert_eq!(read.delay, 10);
            reds.push(read.buffer[0]);
        }

        assert_eq!(reds, [255, 0]);
        assert!(gif.windows(11).any(|window| window == b"NETSCAPE2.0"));
    }

    #[test]
    fn a_frame_of_the_wrong_size_is_refused() {
        start(&ClipStart {
            width: 4,
            height: 2,
        })
        .unwrap();
        let wrong = frame(&ClipFrame {
            rgba: STANDARD.encode([0; 4]),
            delay_ms: 10,
        });
        assert_eq!(wrong.unwrap_err(), "A clip frame holds 4 bytes, not 32");
        assert!(finish().is_ok());
        assert!(finish().is_err());
    }
}
