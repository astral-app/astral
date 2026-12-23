use astral_pluto_capi::marks::{self, Marks};

use crate::handle::Lua;
use crate::host::http;
use crate::plugins::package::PRIVATE_TEXT_API;

fn described(marks: Marks) -> &'static str {
    if marks.contains(Marks::MESSAGE) {
        "message text"
    } else {
        "account data"
    }
}

/// Refuses to send text made from messages or account data to a host the manifest does not name.
pub fn check(lua: &Lua, url: &str, call: &str) -> Result<(), String> {
    let marks = marks::current();

    if marks.is_empty() {
        return Ok(());
    }

    let host = http::url_host(url);
    let Some(plugin) = (unsafe { super::plugin_of(lua.as_ptr()).as_ref() }) else {
        return Ok(());
    };

    if crate::discord::policy::is_discord_host(&host) || plugin.package.lists_network_host(&host) {
        return Ok(());
    }

    let problem = format!(
        "{call}: {} would go to {host}, which network_hosts in manifest.toml does not list",
        described(marks)
    );

    if plugin.package.min_api_version >= PRIVATE_TEXT_API {
        return Err(problem);
    }

    super::developer_log(&format!("{}: {problem}", plugin.identifier()));

    Ok(())
}
