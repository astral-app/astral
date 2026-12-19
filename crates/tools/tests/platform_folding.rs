use astral_tools::platform_folding::fold;

const SOURCE: &str = "local fn pick()\n\tif astral.platform == \"ios\" then\n\t\treturn \"liquid glass\"\n\telseif \"android\" ~= astral.platform then\n\t\treturn \"neither\"\n\telse\n\t\treturn \"material\"\n\tend\nend\nlocal name = astral.platform\nif astral.platform == \"ios\" and ready then\n\tprint(name)\nend\n";

fn folded(platform: &str) -> String {
    String::from_utf8(fold(SOURCE.as_bytes(), platform)).unwrap()
}

#[test]
fn platform_branches_become_preprocessor_blocks() {
    assert_eq!(
        folded("ios"),
        "local fn pick()\n\t$if \"ios\" == \"ios\" then\n\t\treturn \"liquid glass\"\n\t$elseif \"android\" ~= \"ios\" then\n\t\treturn \"neither\"\n\t$else\n\t\treturn \"material\"\n\t$end\nend\nlocal name = \"ios\"\nif \"ios\" == \"ios\" and ready then\n\tprint(name)\nend\n"
    );
}

#[test]
fn each_platform_keeps_only_its_branch() {
    for (platform, kept, dropped) in [
        ("ios", "liquid glass", "material"),
        ("android", "material", "liquid glass"),
    ] {
        let mut code = astral_core::lua::platform_constants::with_defines(
            folded(platform).as_bytes(),
            platform,
        );
        code.extend_from_slice(b"return pick()\n");
        let bytecode = astral_tools::signing::compile_lua("=fold", &code).unwrap();

        let has = |text: &str| {
            bytecode
                .windows(text.len())
                .any(|window| window == text.as_bytes())
        };

        assert!(has(kept), "{platform} lost {kept}");
        assert!(!has(dropped), "{platform} kept {dropped}");
    }
}

#[test]
fn files_the_parser_cannot_read_stay_as_written() {
    let source = "if astral.platform == \"ios\" then\n$if ASTRAL_IOS then\nprint(1)\n$end\nend\n";

    assert_eq!(fold(source.as_bytes(), "ios"), source.as_bytes());
    assert_eq!(
        fold(b"$if ASTRAL_IOS then\nprint(1)\n$end\n", "ios"),
        b"$if ASTRAL_IOS then\nprint(1)\n$end\n"
    );
}
