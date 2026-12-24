use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

struct Addon(PathBuf);

impl Addon {
    fn new(name: &str) -> Addon {
        let folder =
            std::env::temp_dir().join(format!("astral-includes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("addon/parts")).unwrap();
        fs::write(folder.join("secret.lua"), "local secret = 1").unwrap();
        Addon(folder)
    }

    fn folder(&self) -> PathBuf {
        self.0.join("addon")
    }

    fn with(&self, name: &str, source: &str) -> &Addon {
        fs::write(self.folder().join(name), source).unwrap();
        self
    }

    fn outcome(&self, source: &str) -> String {
        astral_pluto::includes::from_folder(
            &self.folder(),
            |source| Cow::Borrowed(source),
            || outcome(source),
        )
    }
}

impl Drop for Addon {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn outcome(source: &str) -> String {
    match astral_pluto::compile(source.as_bytes(), "=main.lua") {
        Ok(_) => "compiled".to_owned(),
        Err(error) => error
            .to_string()
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned(),
    }
}

const OUTSIDE: &str = "main.lua:1: $include only reads files in the addon's own folder";
const MISSING: &str = "main.lua:1: cannot open file for $include";

#[test]
fn a_file_of_the_addon_is_included() {
    let addon = Addon::new("own");
    addon
        .with("parts/names.lua", "$alias one = 1\nlocal two = one + one")
        .with("both.lua", "$include \"parts/names.lua\"");

    assert_eq!(
        addon.outcome("$include \"parts/names.lua\" assert(two == 2)"),
        "compiled"
    );
    assert_eq!(
        addon.outcome("$include \"both.lua\" return two"),
        "compiled"
    );
    assert_eq!(
        addon.outcome("do $include \"both.lua\" end do $include \"both.lua\" end"),
        "compiled"
    );
}

#[test]
fn no_other_file_is_read() {
    let addon = Addon::new("others");
    let outside = addon.0.join("secret.lua");

    assert_eq!(addon.outcome("$include \"../secret.lua\""), OUTSIDE);
    assert_eq!(
        addon.outcome("$include \"parts/../../secret.lua\""),
        OUTSIDE
    );
    assert_eq!(
        addon.outcome(&format!("$include \"{}\"", outside.display())),
        OUTSIDE
    );
    assert_eq!(addon.outcome("$include \"/dev/zero\""), OUTSIDE);
    assert_eq!(addon.outcome("$include \"parts\""), MISSING);
    assert_eq!(addon.outcome("$include \"parts/missing.lua\""), MISSING);
    assert_eq!(addon.outcome("$include \"\""), MISSING);
    assert_eq!(addon.outcome("$include \"a\\0b\""), MISSING);
}

#[cfg(unix)]
#[test]
fn a_link_does_not_lead_out_of_the_addon() {
    use std::os::unix::fs::symlink;

    let addon = Addon::new("links");
    let folder = addon.folder();
    symlink(addon.0.join("secret.lua"), folder.join("link.lua")).unwrap();
    symlink(Path::new("/dev/zero"), folder.join("zero.lua")).unwrap();
    symlink(&addon.0, folder.join("up")).unwrap();

    assert_eq!(addon.outcome("$include \"link.lua\""), OUTSIDE);
    assert_eq!(addon.outcome("$include \"zero.lua\""), OUTSIDE);
    assert_eq!(addon.outcome("$include \"up/secret.lua\""), OUTSIDE);
}

#[test]
fn includes_end() {
    let addon = Addon::new("ends");
    addon
        .with("self.lua", "$include \"self.lua\"")
        .with("one.lua", "$include \"two.lua\"")
        .with("two.lua", "$include \"one.lua\"")
        .with("large.lua", &"-".repeat(2 << 20));

    for level in 0..12 {
        let next = format!("$include \"many{}.lua\" ", level + 1).repeat(2);
        addon.with(&format!("many{level}.lua"), &next);
    }

    addon.with("many12.lua", "");

    for (name, message) in [
        ("self.lua", "this file includes itself"),
        ("one.lua", "this file includes itself"),
        ("many0.lua", "too many $include"),
        ("large.lua", "the included files are too large"),
    ] {
        let outcome = addon.outcome(&format!("$include \"{name}\""));
        assert!(outcome.contains(message), "{name}: {outcome}");
    }
}

#[test]
fn code_without_a_folder_includes_nothing() {
    let addon = Addon::new("none");
    addon.with("own.lua", "");
    assert_eq!(addon.outcome("$include \"own.lua\""), "compiled");
    assert_eq!(
        outcome("$include \"own.lua\""),
        "main.lua:1: $include only works in the files of an addon"
    );
}
