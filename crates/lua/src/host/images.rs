use crate::handle::Lua;
use core::ffi::c_int;

use serde_json::Value;

use crate::api as lua;
use crate::host::api::Outcome;
use crate::host::http::url_host;
use crate::plugins::capability::Capability;
use crate::support::{generated_images, image_cache};

const MAX_URLS: usize = 64;
const MAX_URL: usize = 2048;
const DISCORD_MEDIA_HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

fn owner(lua: &Lua, function: &str) -> Result<String, String> {
    lua.plugin()
        .map(|plugin| plugin.identifier().to_owned())
        .ok_or_else(|| format!("{function}: called outside a plugin"))
}

fn valid_url(url: &str) -> bool {
    url.len() <= MAX_URL && url.starts_with("https://") && !url_host(url).is_empty()
}

fn urls_at(lua: &mut Lua, index: c_int, function: &str) -> Result<Vec<String>, String> {
    let urls = if lua.kind(index) == lua::Type::String {
        vec![lua.check_text(index)?]
    } else {
        let Some(Value::Array(values)) = lua.to_json(index, 0) else {
            return Err(format!("{function}: give an https URL or a list of them"));
        };

        values
            .into_iter()
            .map(|value| value.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default()
    };

    if urls.is_empty() || urls.len() > MAX_URLS {
        return Err(format!("{function}: give 1 to {MAX_URLS} https URLs"));
    }

    if let Some(invalid) = urls.iter().find(|url| !valid_url(url)) {
        return Err(format!("{function}: {invalid} is not an https URL"));
    }

    let discord_only = urls
        .iter()
        .all(|url| DISCORD_MEDIA_HOSTS.contains(&url_host(url).as_str()));
    let reachable = (discord_only && lua.has_permission(Capability::NetDiscord))
        || lua.require_permission(Capability::Network).is_ok();

    if !reachable {
        return Err(format!(
            "{function}: needs network, or net.discord for Discord media"
        ));
    }

    Ok(urls)
}

fn fetch(url: &str, limit: u64) -> Option<Vec<u8>> {
    crate::network::http::fetch_https(url, limit)
}

pub fn prefetch(lua: &mut Lua) -> Outcome {
    let urls = urls_at(lua, 1, "astral.images.prefetch")?;

    for url in &urls {
        super::private_text::check(lua, url, "astral.images.prefetch")?;
    }

    image_cache::prefetch(urls, fetch);

    Ok(0)
}

pub fn pin(lua: &mut Lua) -> Outcome {
    let urls = urls_at(lua, 1, "astral.images.pin")?;

    for url in &urls {
        super::private_text::check(lua, url, "astral.images.pin")?;
    }

    let owner = owner(lua, "astral.images.pin")?;

    if !urls.iter().all(|url| image_cache::pin(&owner, url)) {
        return Err("astral.images.pin: a plugin may pin at most 512 images".into());
    }

    crate::wire::image_pins::pin(&urls);
    image_cache::prefetch(urls, fetch);

    Ok(0)
}

pub fn unpin(lua: &mut Lua) -> Outcome {
    let urls = urls_at(lua, 1, "astral.images.unpin")?;
    let owner = owner(lua, "astral.images.unpin")?;

    let released: Vec<String> = urls
        .into_iter()
        .filter(|url| image_cache::unpin(&owner, url))
        .collect();
    crate::wire::image_pins::unpin(&released);

    Ok(0)
}

pub fn cached(lua: &mut Lua) -> Outcome {
    let url = lua.check_text(1)?;

    lua.push_bool(valid_url(&url) && image_cache::contains(&url));

    Ok(1)
}

pub fn from_png(lua: &mut Lua) -> Outcome {
    let png = lua.check_bytes(1)?;

    if png.len() > generated_images::MAX_IMAGE_BYTES {
        return Err("astral.images.from_png: the PNG is larger than 4 MiB".into());
    }

    if !generated_images::is_png(png) {
        return Err("astral.images.from_png: the bytes are not a PNG".into());
    }

    let name = generated_images::register(png.to_vec());
    lua.push_str(&format!("res://{name}"));

    Ok(1)
}
