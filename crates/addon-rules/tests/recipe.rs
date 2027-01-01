use astral_addon_rules::{AddonKind, manifest_problems};

fn problems(recipe: &str) -> Vec<String> {
    let manifest = format!(
        "id = \"glow\"\nname = \"Glow\"\ndescription = \"Icons that glow in two colors.\"\n\n{recipe}"
    );

    manifest_problems(AddonKind::Pack, "glow", &manifest)
}

#[test]
fn a_recipe_in_sections_passes() {
    let recipe = "[recipe]\npixels = 20\n\n[recipe.fill]\nfrom = \"#8B5CF6\"\nto = \"#EC4899\"\nangle = 90\n\n[recipe.shadow]\ncolor = \"#80000000\"\ny = 1\nblur = 1.5\n";

    assert_eq!(problems(recipe), Vec::<String>::new());
}

#[test]
fn a_recipe_no_phone_can_use_is_reported() {
    for (recipe, named) in [
        ("[recipe]\npixels = 20\n", "fill"),
        ("[recipe.fill]\nfrom = \"purple\"\n", "purple"),
        (
            "[recipe]\npixels = 500\n\n[recipe.fill]\nfrom = \"#8B5CF6\"\n",
            "pixels",
        ),
        (
            "[recipe]\nsparkle = 1\n\n[recipe.fill]\nfrom = \"#8B5CF6\"\n",
            "sparkle",
        ),
    ] {
        let found = problems(recipe);
        assert!(
            matches!(found.as_slice(), [problem] if problem.starts_with("recipe: ") && problem.contains(named)),
            "{found:?}"
        );
    }
}
