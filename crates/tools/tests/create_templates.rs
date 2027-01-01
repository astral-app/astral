use astral_tools::addon_manifests;
use astral_tools::create::{self, TEMPLATES, files};
use astral_tools::plugin_tests::run_folder;
use astral_tools::starters::STARTERS;

#[test]
fn every_template_passes_its_own_tests() {
    for template in &TEMPLATES {
        let folder = std::env::temp_dir().join(format!(
            "astral-template-{}-{}",
            template.name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);

        for (path, contents) in files(
            template,
            "astral.sample-plugin",
            "sample-plugin",
            "Sample Plugin",
            "adrian",
        ) {
            let target = folder.join(path);
            std::fs::create_dir_all(target.parent().expect("parent")).expect("folder");
            std::fs::write(target, contents).expect("write");
        }

        let result = run_folder(&folder);
        std::fs::remove_dir_all(&folder).expect("cleanup");
        assert_eq!(result, Ok(1), "{} template", template.name);
    }
}

#[test]
fn every_starter_passes_lint_at_once() {
    for starter in &STARTERS {
        let parent = std::env::temp_dir().join(format!(
            "astral-starter-{}-{}",
            starter.name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&parent);
        let created = create::run(&[
            "--template".to_owned(),
            starter.name.to_owned(),
            "--dir".to_owned(),
            parent.to_string_lossy().into_owned(),
            "my-sample".to_owned(),
        ]);
        let path = starter.path(&parent, "my-sample");
        let kind = addon_manifests::kind_of(&path);
        let problems = addon_manifests::addon_problems(starter.kind, &path);
        std::fs::remove_dir_all(&parent).expect("cleanup");

        assert_eq!(created, Ok(()), "{}", starter.name);
        assert!(kind == Some(starter.kind), "{}", starter.name);
        assert_eq!(problems, Ok(Vec::new()), "{}", starter.name);
    }
}
