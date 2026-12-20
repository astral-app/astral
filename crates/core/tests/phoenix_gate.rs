use astral_core::diagnostics::phoenix_gate::{
    RETURN_TRUE, evaluators, experiment_offsets, hashed_evaluators, murmur3, referencing_evaluators,
};

const BASE: u64 = 0x1000;
const DESCRIPTOR: u64 = 0x5080;

fn write_words(text: &mut [u8], offset: usize, words: &[u32]) {
    for (index, word) in words.iter().enumerate() {
        text[offset + index * 4..offset + index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
}

fn fixture(indexed: bool) -> (Vec<u8>, Vec<u64>) {
    let mut text = vec![0; 0x300];

    let guard = if indexed {
        [
            0x5292_1508,
            0xf868_6808,
            0xf100_091f,
            0x5400_00e0,
            0x5294_2308,
            0xf868_6808,
            0xb100_051f,
            0x5400_0060,
            0x395b_b408,
            0x3600_0068,
            0x5280_0040,
            0xd65f_03c0,
        ]
    } else {
        [
            0xf940_0008,
            0xf940_0108,
            0xf940_0109,
            0xf100_093f,
            0x5400_00c0,
            0xf946_0508,
            0xb100_051f,
            0x5400_0060,
            0x3960_f508,
            0x3600_0068,
            0x5280_0040,
            0xd65f_03c0,
        ]
    };

    for offset in [0, 0x100] {
        write_words(&mut text, offset, &guard);
    }

    write_words(&mut text, 0x140, &[0x9000_0033, 0x9102_0273]);

    for offset in [0x200, 0x220, 0x240] {
        write_words(&mut text, offset, &[0x9000_0033, 0x9102_0273]);
    }

    (text, vec![BASE, BASE + 0x100, BASE + 0x200])
}

#[test]
fn follows_the_experiment_descriptor_instead_of_the_most_frequent_helper() {
    for indexed in [false, true] {
        let (text, starts) = fixture(indexed);
        assert_eq!(
            evaluators(&text, BASE, &starts, &[DESCRIPTOR]).unwrap(),
            [BASE, BASE + 0x100]
        );
    }
}

#[test]
fn recognizes_register_offset_byte_loads_in_android_guards() {
    let (mut text, starts) = fixture(true);
    let guard = [
        0x5291_c508,
        0x8b08_0008,
        0xf940_0109,
        0xf100_093f,
        0x5400_00e0,
        0xf947_a908,
        0xb100_051f,
        0x5400_0080,
        0x5284_25a8,
        0x3868_6808,
        0x3600_0068,
        0x5280_0040,
        0xd65f_03c0,
    ];

    for offset in [0, 0x100] {
        write_words(&mut text, offset, &guard);
    }

    assert_eq!(
        evaluators(&text, BASE, &starts, &[DESCRIPTOR]).unwrap(),
        [BASE, BASE + 0x100]
    );

    for offset in [0, 0x100] {
        text[offset..offset + 8].copy_from_slice(&RETURN_TRUE);
    }

    assert_eq!(
        evaluators(&text, BASE, &starts, &[DESCRIPTOR]).unwrap(),
        [BASE, BASE + 0x100]
    );
}

#[test]
fn recognizes_both_evaluators_after_their_entries_have_been_patched() {
    let (mut text, starts) = fixture(true);

    for offset in [0, 0x100] {
        text[offset..offset + 8].copy_from_slice(&RETURN_TRUE);
    }

    assert_eq!(
        evaluators(&text, BASE, &starts, &[DESCRIPTOR]).unwrap(),
        [BASE, BASE + 0x100]
    );
}

#[test]
fn refuses_unanchored_incomplete_and_ambiguous_pairs() {
    let (mut text, starts) = fixture(true);
    assert!(evaluators(&text, BASE, &starts, &[DESCRIPTOR + 8]).is_err());
    let guard = text[..48].to_vec();
    text[0x200..0x230].copy_from_slice(&guard);
    assert!(evaluators(&text, BASE, &starts, &[DESCRIPTOR]).is_err());
    text[0x100..0x130].fill(0);
    text[0x200..0x230].fill(0);
    text[0x140..0x148].fill(0);
    assert!(evaluators(&text, BASE, &starts, &[DESCRIPTOR]).is_err());
}

#[test]
fn follows_new_experiment_dates_without_matching_other_phoenix_experiments() {
    let bytes = b"2026-11-phoenix-app-access2027-06-phoenix-app-access2027-06-phoenix-rollout";
    assert_eq!(experiment_offsets(bytes).collect::<Vec<_>>(), vec![0, 26]);
    assert!(
        experiment_offsets(b"garbage-phoenix-app-access")
            .next()
            .is_none()
    );
}

const EARLY_RETURN_GUARD: [u32; 22] = [
    0x5291_6008,
    0xf868_6808,
    0xf100_091f,
    0x5400_0220,
    0x5293_af08,
    0xf868_6808,
    0xb100_051f,
    0x5400_01a0,
    0x528c_baa8,
    0x3868_6808,
    0x3700_0148,
    0x5284_5008,
    0x3868_6808,
    0x7100_051f,
    0x5400_00c1,
    0xd101_c3ff,
    0x9000_0033,
    0x9102_0273,
    0xd503_201f,
    0xd503_201f,
    0x5280_0040,
    0xd65f_03c0,
];

#[test]
fn recognizes_a_single_evaluator_with_early_return_guards() {
    let mut text = vec![0; 0x200];
    write_words(&mut text, 0, &EARLY_RETURN_GUARD);
    let starts = [BASE, BASE + 0x100];
    assert_eq!(
        evaluators(&text, BASE, &starts, &[DESCRIPTOR]).unwrap(),
        [BASE]
    );
    text[..8].copy_from_slice(&RETURN_TRUE);
    assert_eq!(
        evaluators(&text, BASE, &starts, &[DESCRIPTOR]).unwrap(),
        [BASE]
    );
}

#[test]
fn refuses_early_return_guards_that_branch_elsewhere() {
    let mut guard = EARLY_RETURN_GUARD;
    guard[14] = 0x5400_00a1;
    let mut text = vec![0; 0x200];
    write_words(&mut text, 0, &guard);
    assert!(evaluators(&text, BASE, &[BASE, BASE + 0x100], &[DESCRIPTOR]).is_err());
}

const SPLIT_WRAPPER: [u32; 20] = [
    0xf95a_2008,
    0xf100_091f,
    0x5400_0100,
    0x5294_b708,
    0xf868_6808,
    0xb100_051f,
    0x5400_0080,
    0x5284_7da8,
    0x3868_6808,
    0x3600_0068,
    0x5280_0040,
    0xd65f_03c0,
    0xa9bf_7bfd,
    0x9100_03fd,
    0x9400_0006,
    0x1200_1c08,
    0x7100_051f,
    0x1a9f_17e0,
    0xa8c1_7bfd,
    0xd65f_03c0,
];

#[test]
fn finds_a_guarded_wrapper_around_the_evaluator_that_reads_the_experiment() {
    let mut text = vec![0; 0x100];
    write_words(&mut text, 0, &SPLIT_WRAPPER);
    write_words(&mut text, 0x50, &[0xd103_03ff, 0x9000_0033, 0x9102_0273]);
    let starts = [BASE, BASE + 0x50];

    assert_eq!(
        evaluators(&text, BASE, &starts, &[DESCRIPTOR]),
        Ok(vec![BASE])
    );
    assert!(evaluators(&text, BASE, &starts, &[DESCRIPTOR + 8]).is_err());
}

#[test]
fn skips_platform_variants_of_the_access_experiment() {
    let bytes = b"2026-12-phoenix-app-access-desktop2026-11-phoenix-app-access";
    assert_eq!(experiment_offsets(bytes).collect::<Vec<_>>(), vec![34]);
}

const DEFINITION: u64 = DESCRIPTOR - 0x10;
const NAME: u64 = 0x5090;
const ENTRY: u64 = BASE + 4;

fn framed_fixture() -> Vec<u8> {
    let mut text = vec![0; 0x100];
    let guard = [
        0xd65f_03c0,
        0xd103_03ff,
        0xa908_5ff8,
        0xf958_c008,
        0xf100_091f,
        0x5400_0160,
        0xf940_0109,
        0xb100_053f,
        0x5400_0100,
        0x3869_6809,
        0x3700_00c9,
        0x3869_6809,
        0x3400_0089,
        0x9000_0029,
        0x9101_c129,
        0xeb08_013f,
        0x5280_0040,
        0xd65f_03c0,
    ];
    write_words(&mut text, 0, &guard);
    text
}

#[test]
fn follows_the_definition_that_holds_the_experiment_name() {
    let mut text = framed_fixture();

    assert_eq!(
        referencing_evaluators(&text, BASE, &[], &[DEFINITION + 0x10]).unwrap(),
        [ENTRY]
    );

    text[4..12].copy_from_slice(&RETURN_TRUE);

    assert_eq!(
        referencing_evaluators(&text, BASE, &[], &[DEFINITION + 0x10]).unwrap(),
        [ENTRY]
    );
}

#[test]
fn follows_a_direct_reference_without_function_boundaries() {
    let mut text = framed_fixture();
    write_words(&mut text, 0x38, &[0x9102_4129]);

    assert_eq!(
        referencing_evaluators(&text, BASE, &[NAME], &[]).unwrap(),
        [ENTRY]
    );
}

#[test]
fn an_unguarded_reader_of_the_name_is_not_an_evaluator() {
    let mut text = framed_fixture();
    write_words(&mut text, 0x40, &[0x5280_0020]);

    assert!(referencing_evaluators(&text, BASE, &[], &[DEFINITION + 0x10]).is_err());
}

#[test]
fn a_reader_before_a_guarded_function_is_not_an_evaluator() {
    let mut text = framed_fixture();
    text.copy_within(..0x48, 0x10);
    write_words(
        &mut text,
        0,
        &[0xd65f_03c0, 0x9000_0029, 0x9101_c129, 0xd503_201f],
    );

    assert_eq!(
        referencing_evaluators(&text, BASE, &[], &[DEFINITION + 0x10]).unwrap(),
        [ENTRY + 0x10]
    );
}

const HASHED_EVALUATOR: [u32; 40] = [
    0xf954_8008,
    0xf100_091f,
    0x5400_0480,
    0x5297_9c08,
    0x8b08_0008,
    0xf940_0109,
    0xb100_053f,
    0x5400_03e0,
    0x3975_1409,
    0x3700_03a9,
    0x397e_4009,
    0x3400_0369,
    0xd102_03ff,
    0xa905_57f6,
    0xa906_4ff4,
    0xa907_7bfd,
    0x9101_c3fd,
    0x3961_2114,
    0x7100_029f,
    0x529f_6008,
    0x72bb_ea68,
    0x5282_9aa9,
    0x72a3_41e9,
    0x1a88_1122,
    0xaa00_03e8,
    0x9100_03e0,
    0xaa08_03f5,
    0x913a_4101,
    0x97ff_cc5a,
    0xf940_03e8,
    0xf100_091f,
    0x5400_0120,
    0x3940_e3e8,
    0x3718_00e8,
    0xf940_13e8,
    0xf100_051f,
    0x1a9f_17f3,
    0x1400_0004,
    0x5280_0040,
    0xd65f_03c0,
];
const ACCESS_EXPERIMENT: &[u8] = b"2026-11-phoenix-app-access";

#[test]
fn hashes_experiment_names_as_discord_does() {
    assert_eq!(murmur3(ACCESS_EXPERIMENT), 0x1a0f_14d5);
    assert_eq!(murmur3(b"2026-12-phoenix-app-access-desktop"), 0xdf53_fb00);
    assert_eq!(murmur3(b""), 0);
}

#[test]
fn finds_the_evaluator_that_names_the_experiment_by_its_hash() {
    let mut text = vec![0; 0x200];
    write_words(&mut text, 0, &HASHED_EVALUATOR);
    let starts = [BASE, BASE + 0x100];
    assert_eq!(
        hashed_evaluators(&text, BASE, &starts, &[ACCESS_EXPERIMENT]).unwrap(),
        [BASE]
    );
    text[..8].copy_from_slice(&RETURN_TRUE);
    assert_eq!(
        hashed_evaluators(&text, BASE, &starts, &[ACCESS_EXPERIMENT]).unwrap(),
        [BASE]
    );
}

#[test]
fn ignores_guarded_functions_hashing_other_experiments() {
    let mut text = vec![0; 0x200];
    write_words(&mut text, 0, &HASHED_EVALUATOR);
    let starts = [BASE, BASE + 0x100];
    assert!(hashed_evaluators(&text, BASE, &starts, &[b"2026-11-phoenix-rollout"]).is_err());
}

#[test]
fn a_hash_outside_a_guarded_function_is_not_an_evaluator() {
    let mut evaluator = HASHED_EVALUATOR;
    evaluator[38] = 0x5280_0020;
    let mut text = vec![0; 0x200];
    write_words(&mut text, 0, &evaluator);
    assert!(hashed_evaluators(&text, BASE, &[BASE, BASE + 0x100], &[ACCESS_EXPERIMENT]).is_err());
}
