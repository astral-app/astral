use std::path::Path;

use wasm_bindgen_cli_support::Bindgen;

#[derive(Clone, Copy)]
pub enum Target {
    NoModules,
    Web,
}

pub fn generate(wasm: &Path, out_dir: &Path, out_name: &str, target: Target) -> Result<(), String> {
    let mut bindgen = Bindgen::new();
    bindgen
        .input_path(wasm)
        .out_name(out_name)
        .typescript(false)
        .omit_default_module_path(false);
    let configured = match target {
        Target::NoModules => bindgen.no_modules(true).map(|_| ()),
        Target::Web => bindgen.web(true).map(|_| ()),
    };

    configured
        .and_then(|()| bindgen.generate(out_dir))
        .map_err(|error| format!("Failed to generate glue for {}: {error:#}", wasm.display()))
}
