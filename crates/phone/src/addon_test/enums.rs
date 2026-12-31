use astral_core::lua::enums::{ALL, ALL_NUMBERS};

/// astral's enums by name, each with its members and the Lua text of their values.
pub fn enum_blocks() -> Vec<(String, Vec<(String, String)>)> {
    let strings = ALL.iter().map(|(name, members)| {
        let members = members
            .iter()
            .map(|(member, value)| ((*member).to_owned(), format!("{value:?}")))
            .collect();
        ((*name).to_owned(), members)
    });

    let numbers = ALL_NUMBERS.iter().map(|(name, members)| {
        let members = members
            .iter()
            .map(|(member, value)| ((*member).to_owned(), value.to_string()))
            .collect();
        ((*name).to_owned(), members)
    });

    strings.chain(numbers).collect()
}

/// The table that `astral` starts from in a test, written in Lua.
pub fn lua_table() -> String {
    let entries: String = enum_blocks()
        .iter()
        .map(|(name, members)| {
            let lines: String = members
                .iter()
                .map(|(member, value)| format!("\t\t{member} = {value},\n"))
                .collect();
            format!("\t{name} = {{\n{lines}\t}},\n")
        })
        .collect();
    format!("{{\n{entries}}}")
}
