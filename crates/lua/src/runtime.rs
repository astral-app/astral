use std::sync::OnceLock;

use serde_json::Value;

/// What the plugin host asks of the app runtime above it. The runtime installs one at launch;
/// until then every call is skipped.
pub trait Runtime: Sync {
    fn accounts_connected(&self, accounts: &[Value]);
    fn addons_changed(&self);
    fn background_wakes(&self);
    fn reinstall_plugin(&self, identifier: &str);
    fn unsigned_reason(&self, identifier: &str) -> Option<String>;
    fn local_addons(&self) -> Value;
    fn diagnostics_archive(&self) -> Option<Vec<u8>>;
}

static RUNTIME: OnceLock<&'static dyn Runtime> = OnceLock::new();

pub fn install(runtime: &'static dyn Runtime) {
    let _ = RUNTIME.set(runtime);
}

pub fn runtime() -> Option<&'static dyn Runtime> {
    RUNTIME.get().copied()
}
