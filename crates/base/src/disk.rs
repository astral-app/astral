use std::fs::{self, File};
use std::io::Result;
use std::path::Path;

#[cfg(feature = "kill-points")]
use crate::kill_points;

fn step() {
    #[cfg(feature = "kill-points")]
    kill_points::step();
}

pub fn create_dir_all(path: &Path) -> Result<()> {
    step();
    fs::create_dir_all(path)
}

pub fn rename(from: &Path, to: &Path) -> Result<()> {
    step();
    fs::rename(from, to)?;

    #[cfg(feature = "kill-points")]
    kill_points::moved(from, to);

    Ok(())
}

pub fn remove_file(path: &Path) -> Result<()> {
    step();
    fs::remove_file(path)
}

pub fn remove_dir_all(path: &Path) -> Result<()> {
    #[cfg(feature = "kill-points")]
    if kill_points::armed() {
        return kill_points::remove_dir_all(path);
    }

    fs::remove_dir_all(path)
}

pub fn hard_link(from: &Path, to: &Path) -> Result<()> {
    #[cfg(feature = "kill-points")]
    kill_points::allow_hard_link()?;

    step();
    fs::hard_link(from, to)
}

/// Copies a file and waits until the copy is on the disk, so that a power cut can't leave it empty.
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    step();
    fs::copy(from, to)?;

    #[cfg(feature = "kill-points")]
    kill_points::written(to);

    flush(&File::open(to)?, to)
}

pub(crate) fn write(file: &File, path: &Path, contents: &[u8]) -> Result<()> {
    write_unflushed(file, path, contents)?;

    flush(file, path)
}

#[cfg_attr(not(feature = "kill-points"), allow(unused_variables))]
pub(crate) fn write_unflushed(mut file: &File, path: &Path, contents: &[u8]) -> Result<()> {
    use std::io::Write;

    step();
    file.write_all(contents)?;

    #[cfg(feature = "kill-points")]
    kill_points::written(path);

    Ok(())
}

/// Waits until a file that was written without waiting is on the disk.
pub fn flush_written(path: &Path) -> Result<()> {
    flush(&File::open(path)?, path)
}

#[cfg_attr(not(feature = "kill-points"), allow(unused_variables))]
fn flush(file: &File, path: &Path) -> Result<()> {
    step();
    crate::files::flush(file)?;

    #[cfg(feature = "kill-points")]
    kill_points::flushed(path);

    Ok(())
}

pub(crate) fn created() {
    step();
}
