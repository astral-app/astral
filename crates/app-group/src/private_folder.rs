use std::io;
use std::path::Path;
use std::time::SystemTime;

const MOVED: &str = ".astral-moved";
const PARTIAL: &str = ".astral-partial";
const OWN_PREFIX: &str = ".astral";

fn is_ours(name: &str, kept: &[&str]) -> bool {
    kept.contains(&name) || name.starts_with(OWN_PREFIX)
}

fn copied(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }

    std::fs::create_dir_all(to)?;

    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        copied(&entry.path(), &to.join(entry.file_name()))?;
    }

    Ok(())
}

fn last_change(path: &Path) -> Option<SystemTime> {
    let own = std::fs::symlink_metadata(path).ok()?.modified().ok()?;

    if !path.is_dir() {
        return Some(own);
    }

    std::fs::read_dir(path)
        .ok()?
        .flatten()
        .filter_map(|entry| last_change(&entry.path()))
        .chain([own])
        .max()
}

fn names_in(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

/// Takes everything Discord keeps in `visible` over to `private`, once. Nobody can tell which files Discord
/// shares and which are its own, so the originals stay.
fn take_over(visible: &Path, private: &Path, kept: &[&str]) -> io::Result<()> {
    std::fs::create_dir_all(private)?;
    let partial = private.join(PARTIAL);
    let mut moved = Vec::new();

    for name in names_in(visible) {
        let copy = private.join(&name);

        if is_ours(&name, kept) {
            continue;
        }

        if copy.exists() {
            moved.push(name);
            continue;
        }

        if partial.is_dir() {
            std::fs::remove_dir_all(&partial)?;
        }

        copied(&visible.join(&name), &partial)?;
        std::fs::rename(&partial, &copy)?;
        moved.push(name);
    }

    std::fs::write(private.join(MOVED), moved.join("\n"))
}

/// Deletes the originals Discord has left alone while it went on writing to their copies: those are its shared files.
fn drop_replaced(visible: &Path, private: &Path) -> io::Result<()> {
    let list = private.join(MOVED);
    let Some(since) = last_change(&list) else {
        return Ok(());
    };
    let names = std::fs::read_to_string(&list)?;

    for name in names.lines().filter(|name| !name.is_empty()) {
        let (original, copy) = (visible.join(name), private.join(name));
        let changed = |path: &Path| last_change(path).is_some_and(|change| change > since);

        if !original.exists() || changed(&original) || !changed(&copy) {
            continue;
        }

        if original.is_dir() {
            std::fs::remove_dir_all(&original)?;
        } else {
            std::fs::remove_file(&original)?;
        }
    }

    Ok(())
}

/// Makes `private` ready to stand in for Discord's shared container, which `visible` did before.
pub fn prepare(visible: &Path, private: &Path, kept: &[&str]) -> io::Result<()> {
    if private.join(MOVED).exists() {
        drop_replaced(visible, private)
    } else {
        take_over(visible, private, kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    fn folders(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("astral-private-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (visible, private) = (root.join("Documents"), root.join("Shared"));
        std::fs::create_dir_all(visible.join("library")).unwrap();
        std::fs::create_dir_all(visible.join("astral")).unwrap();
        std::fs::write(visible.join("library/push.db"), "old").unwrap();
        std::fs::write(visible.join("own.json"), "own").unwrap();
        (visible, private)
    }

    fn write_later(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(5))
            .unwrap();
    }

    #[test]
    fn everything_but_astrals_own_folder_comes_along_once() {
        let (visible, private) = folders("copy");
        prepare(&visible, &private, &["astral"]).unwrap();
        assert_eq!(
            std::fs::read_to_string(private.join("library/push.db")).unwrap(),
            "old"
        );
        assert!(!private.join("astral").exists() && visible.join("own.json").exists());

        std::fs::write(visible.join("later.txt"), "x").unwrap();
        prepare(&visible, &private, &["astral"]).unwrap();
        assert!(!private.join("later.txt").exists());
    }

    #[test]
    fn an_original_goes_once_discord_writes_to_its_copy_instead() {
        let (visible, private) = folders("drop");
        prepare(&visible, &private, &["astral"]).unwrap();
        write_later(&private.join("library/push.db"), "new");
        write_later(&visible.join("own.json"), "changed");
        prepare(&visible, &private, &["astral"]).unwrap();
        assert!(!visible.join("library").exists());
        assert!(visible.join("own.json").exists() && visible.join("astral").exists());
    }
}
