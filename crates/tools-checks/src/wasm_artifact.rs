use std::path::Path;

pub fn copy(built: &Path, output: &Path) -> Result<(), String> {
    let bytes = std::fs::copy(built, output)
        .map_err(|error| format!("Failed to copy {}: {error}", built.display()))?;
    println!(
        "{}: {bytes} bytes",
        built.file_name().unwrap_or_default().to_string_lossy()
    );
    Ok(())
}
