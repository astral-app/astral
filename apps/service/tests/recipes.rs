use astral_service::recipes::recipe_key;

#[test]
fn only_recipes_of_releases_are_stored() {
    for name in [
        "astral-0.86.0.ipa-recipe",
        "astral-0.86.0.ipa-recipe.sig",
        "astral-0.86.0-slim.ipa-recipe",
        "astral-0.86.0-slim.ipa-recipe.sig",
    ] {
        assert_eq!(recipe_key(name), Some(format!("recipes/{name}")), "{name}");
    }

    for name in [
        "astral-0.86.0.ipa",
        "astral-.ipa-recipe",
        "astral-../secret.ipa-recipe",
        "other-0.86.0.ipa-recipe",
        "astral-0.86.0-evil.ipa-recipe",
    ] {
        assert_eq!(recipe_key(name), None, "{name}");
    }
}
