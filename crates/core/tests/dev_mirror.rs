use astral_core::app::dev_mirror::{
    avc_config, codec_of, config_message, frame_message, length_prefixed, nal_units,
    scaled_size_within,
};

const SPS: &[u8] = &[0x67, 0x42, 0xc0, 0x1f, 0xda, 0x01];
const PPS: &[u8] = &[0x68, 0xce, 0x3c, 0x80];
const IDR: &[u8] = &[0x65, 0x88, 0x84, 0x00];
const START: &[u8] = &[0, 0, 0, 1];
const SHORT_START: &[u8] = &[0, 0, 1];

fn annex_b(units: &[&[u8]]) -> Vec<u8> {
    units
        .iter()
        .enumerate()
        .flat_map(|(index, unit)| {
            let start = if index % 2 == 0 { START } else { SHORT_START };
            [start, unit].concat()
        })
        .collect()
}

#[test]
fn screens_scale_to_the_longest_side_in_even_pixels() {
    assert_eq!(scaled_size_within(1179, 2556, 960), (442, 960));
    assert_eq!(scaled_size_within(640, 480, 960), (640, 480));
    assert_eq!(scaled_size_within(1, 1, 960), (2, 2));
}

#[test]
fn the_decoder_config_carries_the_parameter_sets() {
    let config = avc_config(SPS, PPS).expect("an avcC record");

    assert_eq!(&config[..6], &[1, 0x42, 0xc0, 0x1f, 0xff, 0xe1]);
    assert_eq!(&config[6..8], &(SPS.len() as u16).to_be_bytes());
    assert_eq!(&config[8..8 + SPS.len()], SPS);
    assert_eq!(config[8 + SPS.len()], 1);
    assert!(config.ends_with(PPS));
    assert_eq!(codec_of(SPS).as_deref(), Some("avc1.42c01f"));
    assert!(avc_config(&SPS[..2], PPS).is_none());
}

#[test]
fn annex_b_streams_split_into_units_with_either_start_code() {
    let stream = annex_b(&[SPS, PPS, IDR]);

    assert_eq!(nal_units(&stream), vec![SPS, PPS, IDR]);
    assert_eq!(
        length_prefixed(&[IDR]),
        [&(IDR.len() as u32).to_be_bytes()[..], IDR].concat()
    );
}

#[test]
fn messages_say_what_they_hold() {
    let config = config_message(&[9, 9], 442, 960, "avc1.42c01f");
    let frame = frame_message(&[7], true, 0x0102);

    assert_eq!(config[0], 0);
    assert_eq!(&config[1..5], &[1, 0xba, 3, 0xc0]);
    assert_eq!(config[5], 11);
    assert_eq!(&config[6..17], b"avc1.42c01f");
    assert_eq!(&config[17..], &[9, 9]);
    assert_eq!(&frame[..2], &[1, 1]);
    assert_eq!(&frame[2..10], &0x0102u64.to_be_bytes());
    assert_eq!(&frame[10..], &[7]);
}
