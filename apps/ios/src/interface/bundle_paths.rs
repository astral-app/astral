use std::sync::OnceLock;

use objc2_foundation::{NSBundle, NSURL};

static BUNDLE_PATH: OnceLock<Option<String>> = OnceLock::new();

pub fn resolved_path(url: &NSURL) -> Option<String> {
    let path = url.URLByResolvingSymlinksInPath()?.path()?.to_string();
    (!path.is_empty()).then_some(path)
}

fn bundle_path() -> Option<&'static str> {
    BUNDLE_PATH
        .get_or_init(|| {
            resolved_path(&NSURL::fileURLWithPath(
                &NSBundle::mainBundle().bundlePath(),
            ))
        })
        .as_deref()
}

pub fn is_bundled(path: &str) -> bool {
    bundle_path().is_some_and(|bundle| path.starts_with(bundle))
}
