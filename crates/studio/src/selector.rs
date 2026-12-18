use serde::{Deserialize, Serialize};

const SEPARATORS: [char; 3] = ['.', ':', '/'];
const DYNAMIC_DIGITS: usize = 3;

#[derive(Deserialize)]
pub struct Clicked {
    pub id: String,
    pub kind: String,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct SelectorCalls {
    pub prefix: String,
    pub patch: String,
    pub insert: String,
}

fn first_dynamic(id: &str) -> Option<usize> {
    let bytes = id.as_bytes();
    (0..bytes.len()).find(|&start| {
        bytes[start..]
            .iter()
            .take(DYNAMIC_DIGITS)
            .filter(|byte| byte.is_ascii_digit())
            .count()
            == DYNAMIC_DIGITS
    })
}

pub fn prefix(id: &str) -> &str {
    let Some(dynamic) = first_dynamic(id) else {
        return id;
    };

    id[..dynamic]
        .rfind(SEPARATORS)
        .map_or(&id[..dynamic], |separator| &id[..=separator])
}

fn lua_string(text: &str) -> String {
    let escaped: String = text
        .chars()
        .flat_map(|character| match character {
            '"' => vec!['\\', '"'],
            '\\' => vec!['\\', '\\'],
            '\n' => vec!['\\', 'n'],
            other => vec![other],
        })
        .collect();
    format!("\"{escaped}\"")
}

pub fn calls(clicked: &Clicked) -> SelectorCalls {
    let prefix = prefix(&clicked.id);
    let selector = format!(
        "{{ id = {}, type = {} }}",
        lua_string(prefix),
        lua_string(&clicked.kind)
    );

    SelectorCalls {
        prefix: prefix.to_owned(),
        patch: format!("astral.ui.patch({selector}, fn(node)\n\treturn {{}}\nend)"),
        insert: format!(
            "astral.ui.insert({{ id = {} }}, fn(node)\n\treturn {{ type = \"text\", text = node.key }}\nend)",
            lua_string(prefix)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_stop_before_the_first_generated_part() {
        assert_eq!(prefix("message.1182736450.author"), "message.");
        assert_eq!(prefix("plugin:p123/row"), "plugin:");
        assert_eq!(prefix("settings.general.reload"), "settings.general.reload");
        assert_eq!(prefix("row2"), "row2");
    }

    #[test]
    fn calls_are_ready_to_paste() {
        let made = calls(&Clicked {
            id: "message.1182736450.author".to_owned(),
            kind: "text".to_owned(),
        });

        assert_eq!(
            made.patch,
            "astral.ui.patch({ id = \"message.\", type = \"text\" }, fn(node)\n\treturn {}\nend)"
        );
        assert!(
            made.insert
                .starts_with("astral.ui.insert({ id = \"message.\" }")
        );
    }
}
