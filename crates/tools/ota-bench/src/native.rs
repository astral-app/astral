use astral_core::lua::host::{self as lua_host, Config};

use crate::Runner;

const APP_SETTINGS_RECHECK_MS: u64 = 500;

pub struct Native;

impl Runner for Native {
    fn start(&mut self, root: &str) -> Result<u32, String> {
        let settings = format!("{root}/settings.toml");

        let handle = unsafe {
            astral_core::settings::store::astral_settings_open(
                settings.as_ptr().cast(),
                settings.len(),
                APP_SETTINGS_RECHECK_MS,
            )
        };

        if let Some(mut store) = unsafe { astral_core::settings::store::store(handle) } {
            store.set("astral", "developer-mode", serde_json::Value::Bool(true));
        }

        lua_host::start(
            vec![format!("{root}/plugins")],
            handle,
            true,
            Config {
                storage_path: ":memory:".to_owned(),
                ..Config::default()
            },
        );
        astral_core::app::install_decorators();
        Ok(lua_host::plugin_list().as_array().map_or(0, Vec::len) as u32)
    }

    fn rewrite(&mut self, batch: &[u8]) -> Result<i32, String> {
        Ok(astral_core::app::rewrite(batch).map_or(-1, |output| output.len() as i32))
    }

    fn pump(&mut self) -> Result<(), String> {
        Ok(())
    }
}
