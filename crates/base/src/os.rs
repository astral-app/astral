use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

#[cfg(unix)]
pub use std::os::unix::ffi::OsStrExt;

#[cfg(target_os = "wasi")]
pub use std::os::wasi::ffi::OsStrExt;

#[cfg(unix)]
pub fn owner_uid(metadata: &std::fs::Metadata) -> u32 {
    std::os::unix::fs::MetadataExt::uid(metadata)
}

#[cfg(not(unix))]
pub fn owner_uid(_metadata: &std::fs::Metadata) -> u32 {
    0
}

#[cfg(unix)]
pub fn with_mode(options: &mut OpenOptions, mode: u32) -> &mut OpenOptions {
    std::os::unix::fs::OpenOptionsExt::mode(options, mode)
}

#[cfg(not(unix))]
pub fn with_mode(options: &mut OpenOptions, _mode: u32) -> &mut OpenOptions {
    options
}

#[cfg(unix)]
pub fn without_following(options: &mut OpenOptions) -> &mut OpenOptions {
    std::os::unix::fs::OpenOptionsExt::custom_flags(options, libc::O_NOFOLLOW | libc::O_NONBLOCK)
}

#[cfg(not(unix))]
pub fn without_following(options: &mut OpenOptions) -> &mut OpenOptions {
    options
}

#[cfg(unix)]
pub fn set_file_mode(file: &File, mode: u32) {
    let _ = file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(mode));
}

#[cfg(not(unix))]
pub fn set_file_mode(_file: &File, _mode: u32) {}

#[cfg(unix)]
pub fn set_path_mode(path: &Path, mode: u32) {
    let _ = std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode));
}

#[cfg(not(unix))]
pub fn set_path_mode(_path: &Path, _mode: u32) {}

#[cfg(target_os = "wasi")]
pub fn process_id() -> u32 {
    1
}

#[cfg(not(target_os = "wasi"))]
pub fn process_id() -> u32 {
    std::process::id()
}

/// Where files go that nobody needs later. `std::env::temp_dir` panics in the browser.
#[cfg(target_family = "wasm")]
pub fn temporary_folder() -> PathBuf {
    PathBuf::from("tmp")
}

/// Where files go that nobody needs later.
#[cfg(not(target_family = "wasm"))]
pub fn temporary_folder() -> PathBuf {
    std::env::temp_dir()
}
