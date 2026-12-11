use astral_core::support::chunking::{MAX_CHUNK, MIN_CHUNK, chunks, index, parse_index};

fn sample(length: usize) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1du64;

    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}

#[test]
fn chunks_cover_the_file_within_bounds() {
    let data = sample(300_000);
    let found = chunks(&data);

    assert_eq!(found.first().map(|chunk| chunk.range.start), Some(0));
    assert_eq!(found.last().map(|chunk| chunk.range.end), Some(data.len()));
    assert!(
        found
            .windows(2)
            .all(|pair| pair[0].range.end == pair[1].range.start)
    );
    assert!(
        found[..found.len() - 1]
            .iter()
            .all(|chunk| (MIN_CHUNK..=MAX_CHUNK).contains(&chunk.range.len()))
    );
}

#[test]
fn an_insertion_keeps_most_chunks() {
    let data = sample(300_000);
    let mut edited = data.clone();
    edited.splice(150_000..150_000, b"inserted text".iter().copied());
    let before: std::collections::HashSet<String> = chunks(&data)
        .into_iter()
        .map(|chunk| chunk.digest)
        .collect();
    let after = chunks(&edited);
    let reused = after
        .iter()
        .filter(|chunk| before.contains(&chunk.digest))
        .count();

    assert!(after.len() - reused <= 2, "{reused} of {}", after.len());
}

#[test]
fn index_round_trips_and_rejects_bad_lines() {
    let data = sample(50_000);
    let parsed = parse_index(&index(&data)).unwrap();

    assert_eq!(
        parsed.iter().map(|(_, length)| length).sum::<usize>(),
        data.len()
    );
    assert!(parse_index("abc 12\n").is_none());
    assert!(parse_index(&format!("{} 0\n", "a".repeat(64))).is_none());
}
