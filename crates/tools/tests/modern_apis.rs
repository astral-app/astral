use astral_lint::modern::{
    BYTE_CUT, Finding, GUARD, LOOP_CONCAT, PICTURE_ADDRESS, UNBOUNDED_CACHE, UTF8_LENGTH, findings,
};

fn sdk(path: &str) -> bool {
    matches!(
        path,
        "astral.ui.screen" | "astral.image.measure" | "astral.discord.me"
    )
}

fn lines(source: &str) -> Vec<(usize, String)> {
    findings(source, &sdk)
        .into_iter()
        .map(|Finding { line, message }| (line, message))
        .collect()
}

#[test]
fn guards_on_sdk_functions_are_flagged() {
    let source = "if astral.image.measure then\nend\nlocal me = astral.discord.me and astral.discord.me()\nif type(astral.ui.screen) == \"function\" then end\nif astral.ui.screen == nil then end\n";

    assert_eq!(
        lines(source),
        vec![
            (1, format!("`astral.image.measure` {GUARD}")),
            (3, format!("`astral.discord.me` {GUARD}")),
            (4, format!("`astral.ui.screen` {GUARD}")),
            (5, format!("`astral.ui.screen` {GUARD}")),
        ]
    );
}

#[test]
fn values_and_unknown_paths_are_left_alone() {
    let source = "if astral.settings.values.blocked then end\nlocal x = astral.settings.values.a and astral.discord.relationship(id)\nif astral.media then end\nastral.ui.screen()\n";

    assert!(lines(source).is_empty());
}

#[test]
fn utf8_length_maths_is_flagged_but_code_points_are_not() {
    let source = "local n = utf8.len(text)\nlocal cut = text:sub(1, utf8.offset(text, 10) - 1)\nfor _, code in utf8.codes(text) do end\nlocal s = \"utf8.len(x)\"\n";

    assert_eq!(
        lines(source),
        vec![(1, UTF8_LENGTH.to_owned()), (2, UTF8_LENGTH.to_owned())]
    );
}

#[test]
fn cutting_text_at_a_byte_limit_is_flagged() {
    let source = "local a = text:sub(1, MAX_NAME)\nlocal b = string.sub(text, 1, 4)\nlocal c = text:sub(1, limit - 3)\nlocal d = text:sub(1, #prefix)\nlocal e = kind:sub(1, 6)\nlocal f = text:sub(1, finish)\nlocal g = text:sub(1, #text - #MAX)\n";

    assert_eq!(
        lines(source),
        vec![(1, BYTE_CUT.to_owned()), (3, BYTE_CUT.to_owned())]
    );
}

#[test]
fn top_level_cache_tables_are_flagged() {
    let source = "local resolved = {}\nlocal avatar_cache = {}\nlocal pending = {}\nlocal cache = astral.cache.lru(64)\n\tlocal memo = {}\nlocal cached_at = 0\n";

    assert_eq!(
        lines(source),
        vec![
            (1, UNBOUNDED_CACHE.to_owned()),
            (2, UNBOUNDED_CACHE.to_owned())
        ]
    );
}

#[test]
fn joining_text_inside_a_loop_is_flagged() {
    let source = "local text = \"\"\nfor _, item in ipairs(items) do\n\ttext = text .. item\n\tif item then\n\t\ttext ..= \",\"\n\tend\nend\ntext = text .. \"!\"\n";

    assert_eq!(lines(source), vec![(3, LOOP_CONCAT.to_owned())]);
}

#[test]
fn a_fresh_or_reset_string_inside_a_loop_is_not_flagged() {
    let source = "local current = \"\"\nfor _, item in ipairs(items) do\n\tlocal line = item\n\tline = line .. \"!\"\n\tcurrent ..= item\n\tif item == \" \" then\n\t\tcurrent = \"\"\n\tend\nend\n";

    assert_eq!(lines(source), Vec::new());
}

#[test]
fn joining_text_in_a_function_defined_inside_a_loop_is_not_flagged() {
    let source = "while true do\n\tlocal label = fn()\n\t\tlocal text = \"a\"\n\t\ttext = text .. \"b\"\n\t\treturn text\n\tend\n\tbreak\nend\n";

    assert_eq!(lines(source), Vec::new());
}

#[test]
fn a_picture_address_written_by_hand_is_flagged_but_a_pattern_is_not() {
    let source = "local EMOJIS = \"https://cdn.discordapp.com/emojis/\"\nlocal a = EMOJIS .. id .. \".png\"\nlocal b = \"https://cdn.discordapp.com/avatars/\" .. id\nlocal c = $\"https://cdn.discordapp.com/icons/{id}.png\"\nlocal d = { \"https://cdn.discordapp.com/avatars/\", EMOJIS }\nlocal e = \"https://cdn.discordapp.com/badge-icons/\" .. id\nastral.ui.insert($\"image:{EMOJIS}\")\n";

    assert_eq!(
        lines(source),
        [2, 3, 4].map(|line| (line, PICTURE_ADDRESS.to_owned()))
    );
}
