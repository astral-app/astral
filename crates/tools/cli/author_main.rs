use std::process::ExitCode;

#[allow(deprecated)]
fn install_ring_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn main() -> ExitCode {
    astral_data::give_to_tools();
    install_ring_provider();
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    match astral_tools::author::run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astral-dev: {error}");
            ExitCode::FAILURE
        }
    }
}
