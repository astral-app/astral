use std::path::{Path, PathBuf};

use astral_core::lua::fn_keyword::desugar;
use astral_tools_build::repo;

pub struct Mirror {
    root: PathBuf,
}

impl Mirror {
    pub fn new(work: &Path) -> Result<Self, String> {
        let root = work.join("desugared");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn file(&self, path: &Path) -> Result<String, String> {
        let Ok(relative) = path.strip_prefix(repo::path(&[])) else {
            return Ok(repo::text(path));
        };
        let target = self.root.join(relative);
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let written = if path.extension().is_some_and(|extension| extension == "lua") {
            desugar(&bytes).into_owned()
        } else {
            bytes
        };

        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }

        std::fs::write(&target, written)
            .map_err(|error| format!("{}: {error}", target.display()))?;
        Ok(repo::text(relative))
    }

    pub fn tree(&self, directory: &Path) -> Result<(), String> {
        let entries = std::fs::read_dir(directory)
            .map_err(|error| format!("{}: {error}", directory.display()))?;

        for entry in entries.flatten() {
            let path = entry.path();

            if path.is_dir() {
                self.tree(&path)?;
            } else {
                self.file(&path)?;
            }
        }

        Ok(())
    }
}
