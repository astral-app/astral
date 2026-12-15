use astral_wire::summary::{summarise, summarise_with_words};

const VERSION: u8 = 1;
const CREATE: u8 = 1;
const WORDS: u8 = 11;
const VIEW_MOTION: u16 = 740;

fn motion_batch(words: &[u32]) -> Vec<u8> {
    let mut bytes = vec![VERSION, CREATE];
    bytes.extend_from_slice(&7i32.to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(b"view");
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&VIEW_MOTION.to_le_bytes());
    bytes.push(WORDS);
    bytes.extend_from_slice(&u32::try_from(words.len()).expect("count").to_le_bytes());

    for word in words {
        bytes.extend_from_slice(&word.to_le_bytes());
    }

    bytes
}

#[test]
fn words_mode_lists_every_word_of_a_motion_program() {
    let batch = motion_batch(&[0x15, 0x199, 5, u32::MAX, 300f32.to_bits()]);

    let (_, short) = summarise(&batch);
    let (_, full) = summarise_with_words(&batch);

    assert!(short.contains("[740,11,{\"words\":5}]"), "{short}");
    assert!(
        full.contains(
            "[740,11,{\"words\":[\"00000015\",\"00000199\",\"00000005\",\"ffffffff\",\"43960000\"]}]"
        ),
        "{full}"
    );
}
