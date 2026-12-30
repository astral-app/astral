const ADDON_PATHS: [&str; 2] = ["packages/addons/", "packages/catalog/"];

/// What someone's merged pull requests changed. Both can be true, and each earns its own role.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contribution {
    pub addon_developer: bool,
    pub contributor: bool,
}

impl Contribution {
    pub fn with_path(self, path: &str) -> Self {
        let addon = is_addon_path(path);

        Self {
            addon_developer: self.addon_developer || addon,
            contributor: self.contributor || !addon,
        }
    }

    pub fn is_complete(self) -> bool {
        self.addon_developer && self.contributor
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub contribution: Contribution,
    pub sponsor: bool,
    pub answers: u64,
    pub hours: u64,
}

pub fn is_addon_path(path: &str) -> bool {
    ADDON_PATHS.iter().any(|prefix| path.starts_with(prefix))
}

pub fn classify<'a>(paths: impl IntoIterator<Item = &'a str>) -> Contribution {
    paths
        .into_iter()
        .fold(Contribution::default(), Contribution::with_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDONS: Contribution = Contribution {
        addon_developer: true,
        contributor: false,
    };
    const ASTRAL: Contribution = Contribution {
        addon_developer: false,
        contributor: true,
    };

    #[test]
    fn nothing_merged_gives_no_role() {
        assert_eq!(classify([]), Contribution::default());
    }

    #[test]
    fn addon_and_catalog_changes_give_addon_developer() {
        let found = classify([
            "packages/addons/plugins/quote-card/main.lua",
            "packages/catalog/index.toml",
        ]);
        assert_eq!(found, ADDONS);
    }

    #[test]
    fn a_change_to_astral_itself_adds_contributor_and_keeps_addon_developer() {
        let paths = [
            "packages/addons/plugins/a/main.lua",
            "crates/core/src/lib.rs",
        ];
        assert!(classify(paths).is_complete());
        assert!(classify(paths.into_iter().rev()).is_complete());
    }

    #[test]
    fn lookalike_prefixes_are_outside() {
        assert_eq!(classify(["packages/addons-tools/x"]), ASTRAL);
        assert_eq!(classify(["README.md"]), ASTRAL);
    }
}
