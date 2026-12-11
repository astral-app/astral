use crate::repo;

const USAGE: &str = "usage: astral site-wasm";
const CRATE: [&str; 2] = ["crates", "site"];
const TARGET: &str = "wasm32-unknown-unknown";
const BUILT: &str = "astral_site.wasm";
const OUTPUT: [&str; 3] = ["target", "studio", "site.wasm"];

pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err(USAGE.into());
    }

    let directory = repo::path(&CRATE);
    repo::run(
        &directory,
        "cargo",
        &repo::strings(&["build", "--quiet", "--release", "--target", TARGET]),
    )?;
    let built = directory
        .join("target")
        .join(TARGET)
        .join("release")
        .join(BUILT);
    let output = repo::path(&OUTPUT);

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
    }

    std::fs::copy(&built, &output)
        .map_err(|error| format!("Failed to copy {}: {error}", built.display()))?;
    println!("wrote {}", repo::relative(&output));

    Ok(())
}
