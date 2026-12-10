use saphyr::{LoadableYamlNode, Yaml};

pub fn format_yaml(text: &str) -> String {
    let unix = text.replace("\r\n", "\n");
    let mut lines: Vec<&str> = Vec::new();
    let mut blank = false;

    for line in unix.split('\n') {
        let trimmed = line.trim_end();

        if trimmed.is_empty() {
            blank = !lines.is_empty();
            continue;
        }

        if blank {
            lines.push("");
            blank = false;
        }

        lines.push(trimmed);
    }

    let mut formatted = lines.join("\n");
    formatted.push('\n');
    formatted
}

pub fn problems(file: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();

    if let Err(error) = Yaml::load_from_str(text) {
        found.push(format!("{file}: {error}"));
    }

    for (index, line) in text.split('\n').enumerate() {
        if line.trim_start_matches(' ').starts_with('\t') {
            found.push(format!(
                "{file}:{}: indent with spaces, not tabs",
                index + 1
            ));
        }
    }

    if format_yaml(text) != text {
        found.push(format!(
            "{file}: trailing spaces, repeated blank lines or a missing final newline (run astral format)"
        ));
    }

    found
}
