use astral_tools::addon_manifests::{
    AddonKind, bundle_problems, catalog_entries, catalog_problems, description_problems,
    expected_id, manifest_problems, name_problems, shader_problems, shared_bundle_ids,
};

#[test]
fn a_shader_that_flashes_only_in_a_busy_chat_is_refused() {
    let lit = |when: &str| {
        shader_problems(
            &format!(
                "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {{ return vec4f(vec3f({when}), 1.0); }}"
            ),
            1.0,
        )
    };

    for when in [
        "chat_liveliness() - 0.5",
        "chat_typing() - 0.5",
        "1.0 - chat_quiet_seconds()",
    ] {
        let strobe = format!("step(0.0, {when}) * step(0.5, fract(time * 6.0))");
        let problems = lit(&strobe);
        assert!(
            problems[0].contains("times a second"),
            "{when}: {problems:?}"
        );
    }

    assert_eq!(
        lit("exp(-chat_quiet_seconds() * 4.0)"),
        Vec::<String>::new()
    );
    assert_eq!(lit("chat_liveliness()"), Vec::<String>::new());
}

#[test]
fn a_shader_that_flashes_is_refused() {
    let strobe = |times: f64| {
        format!(
            "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {{ return vec4f(vec3f(step(0.5, fract(time * {times:?}))), 1.0); }}"
        )
    };

    assert_eq!(shader_problems(&strobe(2.0), 1.0), Vec::<String>::new());

    assert_eq!(shader_problems(&strobe(2.0), 2.5).len(), 1);

    for times in [4.0, 10.0, 30.0, 60.0] {
        let problems = shader_problems(&strobe(times), 1.0);
        assert_eq!(problems.len(), 1, "{times}");
        assert!(problems[0].contains("times a second"), "{problems:?}");
    }

    for shader in ["aurora-veil", "deep-tide", "ember-drift"] {
        let source = std::fs::read_to_string(astral_tools_build::repo::path(&[
            "packages",
            "addons",
            "shaders",
            shader,
            "shader.wgsl",
        ]))
        .unwrap();
        assert_eq!(
            shader_problems(&source, 1.0),
            Vec::<String>::new(),
            "{shader}"
        );
    }
}

#[test]
fn plugin_names_match_their_folder_in_title_case() {
    assert!(name_problems(AddonKind::Plugin, "valid-user", "Valid User").is_empty());
    assert!(name_problems(AddonKind::Plugin, "fix-gif-download", "Fix GIF Download").is_empty());
    assert!(name_problems(AddonKind::Plugin, "pronoundb", "PronounDB").is_empty());
    assert_eq!(
        name_problems(AddonKind::Plugin, "valid-user", "ValidUser").len(),
        1
    );
    assert_eq!(
        name_problems(AddonKind::Plugin, "valid-user", "valid user").len(),
        1
    );
}

#[test]
fn internal_and_theme_names_only_need_title_case() {
    assert!(name_problems(AddonKind::Internal, "badges", "astral Badges").is_empty());
    assert!(name_problems(AddonKind::Theme, "astral", "astral").is_empty());
    assert_eq!(
        name_problems(AddonKind::Theme, "ember", "ember glow").len(),
        1
    );
}

#[test]
fn descriptions_are_one_capitalised_sentence() {
    assert!(description_problems("Warm amber accents.").is_empty());
    assert!(description_problems("astral's own badges.").is_empty());
    assert_eq!(description_problems("warm amber accents").len(), 2);
    assert_eq!(
        description_problems(&format!("{}.", "A".repeat(200))).len(),
        1
    );
}

#[test]
fn ids_follow_the_folder() {
    assert_eq!(
        expected_id(AddonKind::Plugin, "image-embeds"),
        "astral.image-embeds"
    );
    assert_eq!(expected_id(AddonKind::Pack, "fluent"), "fluent");
    let problems = manifest_problems(
        AddonKind::Plugin,
        "valid-user",
        "id = \"astral.validuser\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\n",
    );
    assert_eq!(
        problems,
        vec!["id \"astral.validuser\" should be \"astral.valid-user\"".to_owned()]
    );
}

#[test]
fn repository_addons_follow_the_conventions() {
    if let Err(problems) = astral_tools::addon_manifests::check() {
        panic!("{problems}");
    }
}

#[test]
fn catalog_copies_must_match_the_manifest() {
    let catalog = catalog_entries(
        "[[plugins]]\nid = \"astral.valid-user\"\nname = \"ValidUser\"\ndescription = \"Resolves mentions.\"\n",
    )
    .expect("catalog");
    let manifest =
        "id = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\n";
    assert_eq!(
        catalog_problems(manifest, &catalog),
        vec!["name differs from packages/catalog/index.toml".to_owned()]
    );
}

#[test]
fn platforms_must_name_known_platforms() {
    let manifest = "id = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\nplatforms = [\"ios\", \"windows\"]\n";
    assert_eq!(
        manifest_problems(AddonKind::Plugin, "valid-user", manifest),
        vec!["platform \"windows\" should be one of [\"ios\", \"android\"]".to_owned()]
    );
}

#[test]
fn the_catalog_must_copy_platforms() {
    let catalog = catalog_entries(
        "[[plugins]]\nid = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\n",
    )
    .expect("catalog");
    let manifest = "id = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\nplatforms = [\"ios\"]\n";
    assert_eq!(
        catalog_problems(manifest, &catalog),
        vec!["platforms differs from packages/catalog/index.toml".to_owned()]
    );
}

#[test]
fn min_discord_must_be_a_discord_version() {
    let manifest = "id = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\nmin_discord = \"358.0 beta\"\n";
    assert_eq!(
        manifest_problems(AddonKind::Plugin, "valid-user", manifest),
        vec!["min_discord \"358.0 beta\" should be a Discord version such as \"358.0\"".to_owned()]
    );
    let valid = "id = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\nmin_discord = \"358.0\"\n";
    assert!(manifest_problems(AddonKind::Plugin, "valid-user", valid).is_empty());
}

#[test]
fn networked_plugins_must_say_which_hosts_they_reach() {
    let problems = |hosts: &str| {
        manifest_problems(
            AddonKind::Plugin,
            "valid-user",
            &format!(
                "id = \"astral.valid-user\"\nname = \"Valid User\"\ndescription = \"Resolves mentions.\"\npermissions = [\"network\"]\n{hosts}"
            ),
        )
    };

    assert!(problems("")[0].starts_with("network_hosts is missing"));
    assert!(problems("network_hosts = [\"api.example.com\", \"*.example.org\"]").is_empty());
    assert!(problems("network_hosts = [\"*\"]").is_empty());
    assert!(
        problems("network_hosts = [\"*\", \"api.example.com\"]")[0]
            .starts_with("network_hosts has \"*\"")
    );
    assert!(
        problems("network_hosts = [\"https://api.example.com\"]")[0]
            .contains("without a scheme, port or path")
    );
}

#[test]
fn synced_storage_needs_the_storage_permission_and_a_key() {
    let problems = |permissions: &str, keys: &str| {
        manifest_problems(
            AddonKind::Plugin,
            "sample",
            &format!(
                "id = \"astral.sample\"\nname = \"Sample\"\ndescription = \"Does it.\"\npermissions = [{permissions}]\nsynced_storage = [{keys}]\n"
            ),
        )
    };

    assert!(problems("\"storage\"", "\"rules\"").is_empty());
    assert!(problems("\"storage\"", "")[0].contains("is empty"));
    assert!(problems("", "\"rules\"")[0].contains("storage permission"));
}

#[test]
fn every_used_api_needs_a_provider_among_the_addons() {
    let parse = |text: &str| toml::from_str::<toml::Table>(text).expect("manifest");
    let manifests = vec![
        (
            "a/manifest.toml".to_owned(),
            parse("[provides]\napi = 'format@1.2'\n"),
        ),
        (
            "b/manifest.toml".to_owned(),
            parse("[uses]\napi = ['format@1.1', 'gone@1']\n"),
        ),
    ];
    assert_eq!(
        astral_tools::addon_manifests::unprovided_apis(&manifests),
        vec!["b/manifest.toml: uses gone@1, which no addon in packages/addons provides"]
    );
}

#[test]
fn a_misspelled_permission_names_the_real_one() {
    use astral_core::lua::plugins::capability::manifest_problems as permission_problems;

    assert_eq!(
        permission_problems(
            "permissions = [\"discord.message\", \"phoenix.Clipboard\", \"storage\"]"
        ),
        ["permission 'discord.message' does not exist; did you mean 'discord.messages'?"]
    );
    assert!(permission_problems("name = \"No permissions\"").is_empty());
}

#[test]
fn a_bundle_needs_parts_of_its_own_id_and_no_code() {
    let folder = std::env::temp_dir()
        .join(format!("astral-bundle-check-{}", std::process::id()))
        .join("campfire");

    let write = |relative: &str, text: &str| {
        let path = folder.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };

    write("manifest.toml", "id = \"campfire\"\nname = \"Campfire\"\n");
    write("signature", "");
    assert_eq!(bundle_problems(&folder).len(), 1);

    write(
        "theme.toml",
        "id = \"campfire\"\nname = \"Campfire\"\n\n[colors]\n",
    );
    assert_eq!(bundle_problems(&folder), Vec::<String>::new());

    write("main.lua", "return 1");
    assert_eq!(bundle_problems(&folder).len(), 1);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_bundle_never_shares_its_id_with_another_addon() {
    let own = (AddonKind::Bundle, "campfire".to_owned());
    let pack = |id: &str| (AddonKind::Pack, id.to_owned());
    assert!(shared_bundle_ids(&[own.clone(), pack("chimes")]).is_empty());
    assert_eq!(
        shared_bundle_ids(&[own, pack("campfire")]),
        ["bundle \"campfire\" has the id of another addon"]
    );
}

#[test]
fn a_broken_shader_is_not_published() {
    let head = "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f";

    assert!(shader_problems(&format!("{head} {{ return vec4f(at, 0.0, 1.0); }}"), 1.0).is_empty());
    assert_eq!(
        shader_problems(&format!("{head} {{ return at; }}"), 1.0).len(),
        1
    );
}
