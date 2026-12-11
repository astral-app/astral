use astral_core::support::bytes::find;

#[test]
fn short_and_long_haystacks_agree_with_a_naive_search() {
    let long: Vec<u8> = b"cdn.discordapp.com/emojis/".repeat(40);
    let cases: [(&[u8], &[u8]); 8] = [
        (b"https://cdn/stickers/1.webp", b"/stickers/"),
        (b"https://cdn/stickers/1.webp", b".webp"),
        (b"aaab", b"ab"),
        (b"ab", b"abc"),
        (b"", b"a"),
        (b"abc", b""),
        (b"x/icons/y", b"/"),
        (&long, b"emojis/c"),
    ];

    for (haystack, needle) in cases {
        let naive = (needle.len() <= haystack.len())
            .then(|| {
                haystack
                    .windows(needle.len().max(1))
                    .position(|window| window.starts_with(needle))
            })
            .flatten()
            .or(needle.is_empty().then_some(0));

        assert_eq!(find(haystack, needle), naive, "{needle:?}");
    }
}
