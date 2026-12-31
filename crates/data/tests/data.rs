use astral_supply::{INTERNAL_ADDONS, INTRODUCED, LANGUAGES, PERMISSIONS, api, repository};

#[test]
fn programs_contain_what_the_repository_says() {
    astral_data::give_to_tools();

    let languages = LANGUAGES.get();
    assert_eq!(languages.names, repository::locales());
    assert!(languages.names.contains(&repository::ENGLISH));
    assert_eq!((languages.keys)(), repository::keys());

    for name in languages.names {
        assert_eq!((languages.texts)(name), repository::texts(name), "{name}");
    }

    assert_eq!((languages.texts)("xx"), None);
    assert_eq!(api(), repository::api());
    assert_eq!(*PERMISSIONS.get(), repository::permissions());
    assert_eq!(*INTRODUCED.get(), repository::introduced());

    let stored = repository::internal_addons();
    let given = INTERNAL_ADDONS.get();
    assert_eq!(given.len(), stored.len());

    for (given, stored) in given.iter().zip(stored) {
        assert_eq!(given.name, stored.name);
        assert!(given.files == stored.files, "{}", given.name);
    }
}
