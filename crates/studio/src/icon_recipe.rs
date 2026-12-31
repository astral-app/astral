use std::collections::BTreeMap;

use astral_icon_recipe::{Recipe, restyled_png};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;

/// Icons to redraw by a recipe, as PNG files in Base64.
#[derive(Deserialize)]
pub struct RestyleRequest {
    recipe: Recipe,
    icons: BTreeMap<String, String>,
}

/// The redrawn icons. Those that stay as they are, such as icons in colour, are left out.
pub fn restyled(request: &RestyleRequest) -> BTreeMap<String, String> {
    request
        .icons
        .iter()
        .filter_map(|(name, file)| {
            let file = restyled_png(&STANDARD.decode(file).ok()?, &request.recipe)?;

            Some((name.clone(), STANDARD.encode(file)))
        })
        .collect()
}
