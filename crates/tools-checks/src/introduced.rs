use std::collections::BTreeMap;
use std::fmt::Write as _;

use astral_core::plugins::package::ApiVersion;
use astral_tools_build::repo;

const LINE_LENGTH: usize = 120;
const FILE: &str = "packages/sdk/introduced.toml";

pub fn table(introduced: &BTreeMap<String, ApiVersion>) -> String {
    let mut versions: BTreeMap<ApiVersion, Vec<&str>> = BTreeMap::new();

    for (name, version) in introduced {
        if *version > ApiVersion::default() && name.starts_with("astral.") {
            versions.entry(*version).or_default().push(name);
        }
    }

    versions
        .iter()
        .rev()
        .fold(String::new(), |mut text, (version, names)| {
            let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
            let line = format!("\"{version}\" = [{}]", quoted.join(", "));

            if line.len() <= LINE_LENGTH {
                let _ = writeln!(text, "{line}");
            } else {
                let _ = writeln!(text, "\"{version}\" = [\n\t{},\n]", quoted.join(",\n\t"));
            }

            text
        })
}

pub fn run(check: bool) -> Result<(), String> {
    let path = repo::path(&[FILE]);
    let wanted = table(&crate::api_floor::introduced_now()?);

    if std::fs::read_to_string(&path).is_ok_and(|known| known == wanted) {
        return Ok(());
    }

    if check {
        return Err(format!("{FILE} is stale; run astral sdk introduced"));
    }

    std::fs::write(&path, wanted).map_err(|error| format!("{FILE}: {error}"))?;
    println!("wrote {FILE}");

    Ok(())
}
