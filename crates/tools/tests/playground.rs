use astral_tools::playground::{wasi_sdk_digest, wasi_sdk_name, wasi_sdk_url};

#[test]
fn every_host_has_a_pinned_wasi_sdk() {
    for host in ["arm64-macos", "x86_64-macos", "arm64-linux", "x86_64-linux"] {
        assert_eq!(wasi_sdk_digest(host).map(str::len), Some(64), "{host}");
    }

    assert_eq!(wasi_sdk_digest("riscv64-linux"), None);
}

#[test]
fn wasi_sdk_url_names_the_release_asset() {
    assert_eq!(wasi_sdk_name("x86_64-linux"), "wasi-sdk-34.0-x86_64-linux");
    assert_eq!(
        wasi_sdk_url("arm64-macos"),
        "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/wasi-sdk-34.0-arm64-macos.tar.gz"
    );
}
