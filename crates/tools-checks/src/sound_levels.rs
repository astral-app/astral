use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

const BARS: usize = 40;
const LOUDEST: f32 = 100.0;
const QUIETEST: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub length_ms: u64,
    pub levels: Vec<u8>,
}

fn bars(samples: &[f32]) -> Vec<u8> {
    let size = samples.len().div_ceil(BARS).max(1);
    let loudness: Vec<f32> = samples
        .chunks(size)
        .map(|part| {
            let energy: f32 = part.iter().map(|sample| sample * sample).sum();
            (energy / part.len() as f32).sqrt()
        })
        .collect();
    let most = loudness.iter().copied().fold(f32::EPSILON, f32::max);

    loudness
        .iter()
        .map(|level| ((level / most).sqrt() * LOUDEST) as u8)
        .map(|level| level.max(QUIETEST))
        .collect()
}

pub fn heard(file: &Path) -> Option<Heard> {
    let source = Box::new(std::fs::File::open(file).ok()?);
    let mut hint = Hint::new();
    hint.with_extension(file.extension()?.to_str()?);

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            MediaSourceStream::new(source, Default::default()),
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .ok()?;
    let track = format.default_track(TrackType::Audio)?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(
            track.codec_params.as_ref()?.audio()?,
            &AudioDecoderOptions::default(),
        )
        .ok()?;
    let mut samples = Vec::new();
    let mut piece: Vec<f32> = Vec::new();
    let mut a_second = 0;

    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }

        let Ok(sound) = decoder.decode(&packet) else {
            continue;
        };
        a_second = sound.spec().rate() as usize * sound.num_planes();
        sound.copy_to_vec_interleaved(&mut piece);
        samples.append(&mut piece);
    }

    (a_second > 0 && !samples.is_empty()).then(|| Heard {
        length_ms: (samples.len() * 1000 / a_second) as u64,
        levels: bars(&samples),
    })
}

#[cfg(test)]
mod tests {
    use astral_tools_build::repo;

    use super::{BARS, bars, heard};

    #[test]
    fn a_sound_is_as_loud_as_it_gets_in_one_place() {
        let file = repo::path(&["packages/addons/sound-packs/chimes/sounds/message1.m4a"]);
        let heard = heard(&file).expect("a sound");

        assert!((50..10_000).contains(&heard.length_ms), "{heard:?}");
        assert!(heard.levels.len() <= BARS);
        assert!(heard.levels.iter().any(|level| *level >= 99));
    }

    #[test]
    fn silence_and_short_sounds_still_have_bars() {
        assert_eq!(bars(&[0.0; 80]), [4; 40]);
        assert_eq!(bars(&[0.5, -0.5]), [100, 100]);
    }
}
