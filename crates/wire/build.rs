use std::env;
use std::fs;
use std::path::PathBuf;

fn properties(list: &str) -> Vec<(String, u16)> {
    list.lines()
        .filter_map(|line| {
            let (name, fallback) = line.split_once('=')?;
            Some((name.trim().to_string(), fallback.trim().parse().ok()?))
        })
        .collect()
}

const KEYWORDS: [&str; 4] = ["loop", "type", "move", "match"];

fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);

    for character in name.chars() {
        if character.is_ascii_uppercase() {
            out.push('_');
            out.push(character.to_ascii_lowercase());
        } else {
            out.push(character);
        }
    }

    if KEYWORDS.contains(&out.as_str()) {
        out.insert_str(0, "r#");
    }

    out
}

fn generated(properties: &[(String, u16)]) -> String {
    let fields: String = properties
        .iter()
        .map(|(name, _)| format!("    pub {}: u16,\n", snake_case(name)))
        .collect();
    let fallbacks: String = properties
        .iter()
        .map(|(name, fallback)| format!("    {}: {fallback},\n", snake_case(name)))
        .collect();
    let names: String = properties
        .iter()
        .map(|(name, _)| format!("    \"{name}\",\n"))
        .collect();
    let setters: String = properties
        .iter()
        .enumerate()
        .map(|(index, (name, _))| {
            format!("        {index} => self.{} = value,\n", snake_case(name))
        })
        .collect();
    let getters: String = properties
        .iter()
        .enumerate()
        .map(|(index, (name, _))| format!("        {index} => Some(self.{}),\n", snake_case(name)))
        .collect();

    format!(
        "#[repr(C)]\n#[derive(Clone, Copy)]\npub struct AstralWireProperties {{\n{fields}}}\n\n\
         pub const FALLBACK: AstralWireProperties = AstralWireProperties {{\n{fallbacks}}};\n\n\
         pub const NAMES: [&str; {count}] = [\n{names}];\n\n\
         impl AstralWireProperties {{\n    pub fn set(&mut self, index: usize, value: u16) {{\n        match index {{\n{setters}        _ => {{}}\n        }}\n    }}\n\n    pub fn get(&self, index: usize) -> Option<u16> {{\n        match index {{\n{getters}        _ => None,\n        }}\n    }}\n}}\n",
        count = properties.len()
    )
}

fn main() {
    let list = PathBuf::from("properties.toml");
    println!("cargo:rerun-if-changed={}", list.display());
    let text = fs::read_to_string(&list).expect("properties.toml");
    let properties = properties(&text);
    assert!(
        !properties.is_empty(),
        "no ViewWire properties in properties.toml"
    );
    let output = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("properties.rs");
    fs::write(output, generated(&properties)).expect("write properties.rs");
}
