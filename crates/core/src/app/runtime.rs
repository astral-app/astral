use serde_json::Value;

struct AppRuntime;

impl crate::lua::runtime::Runtime for AppRuntime {
    fn accounts_connected(&self, accounts: &[Value]) {
        super::star_prompt::note_accounts(accounts);
    }

    fn addons_changed(&self) {
        super::cloud::local_changed();
    }

    fn background_wakes(&self) {
        super::host::wake_tweens();
    }

    fn reinstall_plugin(&self, identifier: &str) {
        crate::settings::pages::reinstall_plugin(identifier);
    }

    fn unsigned_reason(&self, identifier: &str) -> Option<String> {
        crate::plugins::signers::unsigned_reason(identifier)
    }

    fn local_addons(&self) -> Value {
        super::local_addons::running()
    }

    fn diagnostics_archive(&self) -> Option<Vec<u8>> {
        super::debug::archive(&super::debug::environment())
    }
}

pub fn install() {
    crate::lua::runtime::install(&AppRuntime);
    super::wire_runtime::install();
}
