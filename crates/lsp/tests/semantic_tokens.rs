use astral_lsp::semantic_tokens;

#[test]
fn tokens_are_relative_and_split_per_line() {
    let data = semantic_tokens("local fn greet(name)\n\tprint(name) --[[a\nb]]\nend");
    let tokens: Vec<&[u32]> = data.chunks(5).collect();

    assert_eq!(tokens[0], [0, 0, 5, 0, 0]);
    assert_eq!(tokens[1], [0, 6, 2, 0, 0]);
    assert_eq!(tokens[2], [0, 3, 5, 4, 0]);
    assert!(tokens.contains(&[1, 1, 5, 4, 1].as_slice()));
    assert!(
        tokens
            .iter()
            .any(|token| token[3] == 2 && token[2] == 3 && token[0] == 1)
    );
    assert_eq!(*tokens.last().unwrap(), [1, 0, 3, 0, 0]);
}
