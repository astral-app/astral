use std::path::Path;

use wasm_opt::{Feature, OptimizationOptions};

const WASM_FEATURES: [Feature; 9] = [
    Feature::MutableGlobals,
    Feature::TruncSat,
    Feature::BulkMemory,
    Feature::SignExt,
    Feature::ReferenceTypes,
    Feature::Multivalue,
    Feature::ExceptionHandling,
    Feature::Simd,
    Feature::TailCall,
];

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |metadata| metadata.len())
}

pub fn shrink(built: &Path, output: &Path) -> Result<(), String> {
    let mut options = OptimizationOptions::new_optimize_for_size();

    for feature in WASM_FEATURES {
        options.enable_feature(feature);
    }

    if let Err(error) = options.run(built, output) {
        eprintln!("wasm-opt skipped {}: {error}", built.display());
        std::fs::copy(built, output)
            .map_err(|error| format!("Failed to copy {}: {error}", built.display()))?;
        return Ok(());
    }

    println!(
        "wasm-opt {}: {} -> {} bytes",
        built.file_name().unwrap_or_default().to_string_lossy(),
        file_size(built),
        file_size(output)
    );

    Ok(())
}
