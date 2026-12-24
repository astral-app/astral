#[cfg(not(target_family = "wasm"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let path = std::env::args().nth(1).expect("script path");
    let source = std::fs::read(&path).expect("readable script");
    let name = format!(
        "@{}",
        std::path::Path::new(&path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("script")
    );
    print!("{}", astral_pluto_vm::run_to_string(&source, &name));
}
