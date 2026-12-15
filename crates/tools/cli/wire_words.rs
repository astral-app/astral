const USAGE: &str = "usage: astral wire-words <batch.bin>...";

fn batch_line(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("Failed to read {path}: {error}"))?;
    let (_, line) = astral_core::wire::summary::summarise_with_words(&bytes);

    Ok(line)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.is_empty() {
        return Err(USAGE.into());
    }

    for path in arguments {
        println!("{}", batch_line(path)?);
    }

    Ok(())
}
