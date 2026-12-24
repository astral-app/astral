#[path = "model/mod.rs"]
mod model;

const TABLE_ROUNDS: u64 = 400;
const TEXT_ROUNDS: u64 = 4000;
const TABLE_BYTES: usize = 600;
const TEXT_BYTES: usize = 40;

fn rounds(usual: u64) -> std::ops::Range<u64> {
    let from = std::env::var("ASTRAL_MODEL_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or(1);

    from..from + usual
}

fn random_bytes(seed: u64, count: usize) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;

    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 32) as u8
        })
        .collect()
}

#[test]
fn a_table_holds_what_a_plain_map_does() {
    for seed in rounds(TABLE_ROUNDS) {
        model::tables::check(&random_bytes(seed, TABLE_BYTES));
    }
}

#[test]
fn patterns_find_what_a_plain_matcher_does() {
    for seed in rounds(TEXT_ROUNDS) {
        model::text::check(&random_bytes(seed, TEXT_BYTES));
    }
}

#[test]
fn a_caret_is_an_ordinary_character_for_gmatch() {
    let found = model::pattern::every(b"^hh", b"^h").ok().unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        astral_pluto_vm::run_to_string(
            b"for found in (\"hello ^h\"):gmatch(\"^h\") do print(found) end",
            "=gmatch"
        ),
        "^h\n"
    );
}
