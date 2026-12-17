const USAGE: &str = "usage: astral wire-words <batch.bin>... | --capture <screen.bin>";

fn batch_line(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("Failed to read {path}: {error}"))?;
    let (_, line) = astral_core::wire::summary::summarise_with_words(&bytes);

    Ok(line)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.is_empty() {
        return Err(USAGE.into());
    }

    if let [flag, path] = arguments
        && flag == "--capture"
    {
        return print_capture(path);
    }

    for path in arguments {
        println!("{}", batch_line(path)?);
    }

    Ok(())
}

fn print_capture(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("Failed to read {path}: {error}"))?;
    let screen = astral_core::wire::capture::decode(&bytes)?;

    for (place, batch) in screen.batches.iter().enumerate() {
        let (_, line) = astral_core::wire::summary::summarise_with_words(batch);
        println!("{} {line}", place + 1);
    }

    Ok(())
}
