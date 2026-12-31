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

pub(crate) fn write(mut file: &File, path: &Path, contents: &[u8]) -> Result<()> {
    use std::io::Write;

    step();
    file.write_all(contents)?;

    #[cfg(feature = "kill-points")]
    kill_points::written(path);

    flush(file, path)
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
