use astral_core::diagnostics::locate::{AstralImageView, debug_struct};

const USAGE: &str = "usage: astral layout <PhoenixFatClient> <Struct>...";

pub fn run(arguments: &[String]) -> Result<(), String> {
    let [binary, structs @ ..] = arguments else {
        return Err(USAGE.into());
    };

    if structs.is_empty() {
        return Err(USAGE.into());
    }

    let bytes =
        std::fs::read(binary).map_err(|error| format!("Failed to read {binary}: {error}"))?;
    let view = AstralImageView {
        image: bytes.as_ptr(),
        length: bytes.len(),
        slide: 0,
        file: 1,
    };

    for name in structs {
        let Some(fields) = debug_struct(&view, name) else {
            println!("{name}: no derived Debug found");
            continue;
        };

        println!("{name}");

        for (field, offset) in fields {
            println!("  0x{offset:04x}  {field}");
        }
    }

    Ok(())
}
