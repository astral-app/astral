use std::process::ExitCode;

use astral_tools::{
    android, android_compat, api_diff, app_icons, apt_repo, attestation, avd, bump, check, ci_run,
    compat, crash_test, create, dependabot, dev, device, dictionary, discord_assets, discord_build,
    discord_strings, doctor, e2e, extension_web, feed, fluent_emoji, fuzz, i18n, icon_match,
    ios_package, ios_sdk, ipa, ipa_patches, ipa_recipe, issues, lint, lsp, mcp, og, palette,
    parity, phoenix_layout, phone_bench, previews, previous_versions, proto_fixture, readme,
    release, release_notes, release_recipes, release_upload, render, repo, sbom, sideload,
    site_wasm, stage, stand_in, step_times, studio_phone, test, third_party, toml_get, toolchain,
    vphone, watch, website, wire_diff, wire_words, worker, yoga_cases,
};

type Run = fn(&[String]) -> Result<(), String>;

const COMMANDS: &[(&str, &str, Run)] = &[
    (
        "android",
        "android <build|deploy|download|symbolicate|verify|version> ...",
        android::run,
    ),
    ("api", "api diff [--base <ref>]", api_diff::run),
    (
        "android-compat",
        "android-compat (--channel <stable|beta|alpha> | --apk <Discord.apk> [--apk <split.apk> ...]) [--results android-compat.toml] [--report android-compat.md]",
        android_compat::run,
    ),
    (
        "android-core",
        "android-core [--ndk <directory>] [--output <directory>]",
        android::core,
    ),
    (
        "avd",
        "avd <boot|stop|status|discord|deploy|launch|screenshot|open|tap|settings|logs> ...",
        avd::run,
    ),
    (
        "app-icons",
        "app-icons (compiles apps/ios/app-icons/*.icon with Xcode, for build-ipa to add to Discord's icons)",
        app_icons::run,
    ),
    (
        "apt-repo",
        "apt-repo [--base <repo URL>] <repo directory with debs/>",
        apt_repo::run,
    ),
    ("bench", "bench [divan filter ...]", fuzz::bench),
    (
        "build-ipa",
        "build-ipa --ipa <decrypted Discord.ipa> [--deb <astral.deb>] [--output <astral.ipa>]",
        ipa::run,
    ),
    (
        "ipa-recipe",
        "ipa-recipe <astral.ipa>... | --sign <astral.ipa-recipe | astral.ipa-patches>... (writes <astral.ipa>-recipe, which phones use to build the IPA from the installed app, or the .sig that makes them trust it)",
        ipa_recipe::run,
    ),
    (
        "store-recipes",
        "store-recipes <astral.ipa-recipe | astral.ipa-recipe.sig>... (keeps them at api.astral.llc, from a release workflow)",
        release_recipes::run,
    ),
    (
        "ipa-patches",
        "ipa-patches --from <older.ipa> [--from <older.ipa>]... <astral.ipa>... (writes <astral.ipa>-patches and their data, which phones use to build the IPA from an app with an older Discord)",
        ipa_patches::run,
    ),
    (
        "check",
        "check [--staged] [--types] [--text] [file ...]",
        check::run,
    ),
    (
        "ci",
        "ci run <job> [--workflow <file>] [--matrix key=value] [--image <ref>] [--dry-run]",
        ci_run::run,
    ),
    (
        "extension",
        "extension --output <directory> [--bundle-id <host bundle id>]",
        ipa::extension,
    ),
    (
        "extension-web",
        "extension-web build",
        extension_web::run_command,
    ),
    ("bump", "bump [--minor] <addon folder> ...", bump::run),
    ("dictionary", "dictionary", dictionary::run),
    (
        "release",
        "release [--minor | --patch] [--dry-run] [--next | --last] | release --stamp <version> | release --record <version> | release --catalog <version>",
        release::run,
    ),
    (
        "release-upload",
        "release-upload --release <id> <directory>",
        release_upload::run,
    ),
    (
        "sbom",
        "sbom --version <version> --output <file.cdx.json>",
        sbom::run,
    ),
    (
        "release-notes",
        "release-notes [--since <tag>]",
        release_notes::run,
    ),
    (
        "compat",
        "compat --ipa <decrypted Discord.ipa> [--channel stable] [--baseline compat.toml] [--results compat.toml] [--report report.md]",
        compat::run,
    ),
    (
        "create",
        "create [--template decorator|sheet|command|interceptor] [--name <name>] [--author <name>] [--dir <directory>] <id>",
        create::run,
    ),
    (
        "dependabot",
        "dependabot merge (merge a passing patch, minor or submodule Dependabot update)",
        dependabot::run,
    ),
    ("deploy", "deploy [--device <udid>]", device::deploy),
    (
        "toolchain",
        "toolchain bump [--date <YYYY-MM-DD>] (move rust-toolchain.toml and every pin to the newest nightly Whizzler supports)",
        toolchain::run,
    ),
    (
        "dev",
        "dev <status|push|watch|eval|logs|theme|backup> ...",
        dev::run,
    ),
    ("doctor", "doctor", doctor::run),
    (
        "previews",
        "previews one <kind> <folder> <output folder> (pictures of an addon on the simulated phone)",
        previews::run,
    ),
    (
        "og",
        "og [--output target/og] (draw the link preview cards for every catalog addon and the studio)",
        og::run,
    ),
    (
        "site-wasm",
        "site-wasm (rebuild target/studio/site.wasm, catalog.wasm, projects.wasm, app-check.wasm and shader-check.wasm: the site's TOML parser, highlighter, addon listing, studio projects, signed app check and shader check)",
        site_wasm::run,
    ),
    (
        "e2e",
        "e2e [--device vphone|avd|studio] [--output <dir>] <scenario.toml>... | e2e [--seconds 60] record <scenario.toml>",
        e2e::run,
    ),
    (
        "crash",
        "crash <issue number|report.md> [--trials 400] [--old] [--write] | crash check (finds steps that fail like an addon's crash report, and keeps them as a test)",
        crash_test::run,
    ),
    (
        "parity",
        "parity [--all] [--update] [scenario.toml]... | parity languages | parity words | parity leftovers | parity controls <PhoenixFatClient> | parity [--device vphone|avd] record [scenario.toml]...",
        parity::run,
    ),
    (
        "feed",
        "feed app-sources --template <app-repo.toml> --site <directory> --date <ISO date> [--ipa <astral.ipa> --slim <astral-slim.ipa> --url <release download folder> [--description <text>]]",
        feed::run,
    ),
    (
        "format",
        "format [--shorter] [<addon folder or Lua file>...] (space, wrap and indent these; --shorter only writes `rows[] = row`, `x is table` and `on ? a : b` where they mean the same; without any, format the repository)",
        lint::format,
    ),
    (
        "oxc-config",
        "oxc-config (write .oxlintrc.json and .oxfmtrc.json from oxc.toml)",
        astral_tools::web_lint::write_configs_command,
    ),
    (
        "i18n",
        "i18n import <unbound i18n dir> <plugin i18n dir> [--keys A,B] | coverage [--min <percent>] | borrow --ipa <Discord.ipa>",
        i18n::run,
    ),
    (
        "fluent-emoji",
        "fluent-emoji <pack folder> [code points ...] (writes the pack's animated emoji again, smaller, from Microsoft's originals)",
        fluent_emoji::run,
    ),
    (
        "fuzz",
        "fuzz [--target rewrite] [--seconds 60] [--corpus <directory>]",
        fuzz::fuzz,
    ),
    ("lint", "lint [--only rust,lua,native,web]", lint::run),
    ("lsp", "lsp [--check <files>]", |arguments| {
        lsp::run(arguments, repo::version())
    }),
    ("mcp", "mcp", mcp::run),
    (
        "mutants",
        "mutants [--shard 0/10] [--in-diff changes.diff] [--names missed.txt] [--jobs 2] [--minutes 150] [--output mutants.out] (builds core's tests once with every deliberate mistake in them and runs those that reach each one; cargo-mutants lists the mistakes)",
        astral_tools_checks::mutants::run,
    ),
    (
        "objc-index",
        "objc-index (lists the Objective-C selectors apps/ios sends, with their types from Apple's API)",
        astral_tools_checks::objc_index::run,
    ),
    (
        "proto-fixture",
        "proto-fixture <captured.pb> <sanitized.pb>",
        proto_fixture::run,
    ),
    (
        "toml",
        "toml get <file> <dotted.key> [--default <text>]",
        toml_get::run,
    ),
    (
        "step-times",
        "step-times [--at <time>] [--dry-run]",
        step_times::run,
    ),
    (
        "studio",
        "studio phone [--port <port>] [--scene <scene>] [plugin folder]... | open <target> | screenshot [<png>] [--moment <n>] [--offline] | build [--preview] | icons | screen <capture> <name> | data <dir> | defaults [--check] | frames [--browser chrome|firefox|<path>] [--url <page>] [--budget <ms>] | refresh [--only <capture>] [--write]",
        studio_phone::run,
    ),
    (
        "site",
        "site addons | listings <directory> | remixes | plugin-count | release | sideload-tools | studio-manifest (the data the website builds from)",
        astral_tools_checks::site_addons::run,
    ),
    (
        "website",
        "website simulator digest | modules digest | simulator check | bundle <directory> | pictures served | pictures store",
        website::run,
    ),
    ("build-deb", "build-deb [--suffix <text>]", ios_package::run),
    (
        "open-settings",
        "open-settings [--device <udid>] [row]",
        device::open_settings,
    ),
    (
        "discord-assets",
        "discord-assets --ipa <Discord.ipa> [--apk <base.apk>]",
        discord_assets::run,
    ),
    (
        "discord-build",
        "discord-build --ipa <Discord.ipa> [--report <report.md>] [--update] | archive (what a Discord build changes for the studio; archive keeps each build's palette for the studio's build switcher)",
        discord_build::run,
    ),
    (
        "discord-strings",
        "discord-strings --ipa <Discord.ipa>",
        discord_strings::run,
    ),
    (
        "issues",
        "issues <triage <number> | stale | forms [--check]>",
        issues::run,
    ),
    (
        "icon-match",
        "icon-match [--into <icon pack icons folder>] [--max-distance <score>] [--top <n>] <folder of PNGs>",
        icon_match::run,
    ),
    (
        "layout",
        "layout <PhoenixFatClient> <Struct>...",
        phoenix_layout::run,
    ),
    (
        "palette",
        "palette <phoenix --ipa <Discord.ipa> [--apk <apk>] | semantic --source <generated-definitions.tsx> --origin <description>> [--output <toml>]",
        palette::run,
    ),
    (
        "prepare-ios",
        "prepare-ios [--directory <directory>]",
        ios_sdk::run,
    ),
    ("readme", "readme [--check]", readme::run),
    (
        "render",
        "render <sheet|toast|insert|decoration> <spec.toml|spec.json|-> [--output <png>] [--width 390] [--scale 2] [--font <ttf>] [--mono <ttf>] [--offline]",
        render::run,
    ),
    (
        "phone-test",
        "phone-test <plugin folder> <test file> [--platform <ios|android>]",
        phone_bench::run,
    ),
    ("replay", "replay <plugin>... <capture>", fuzz::replay),
    (
        "sdk",
        "sdk <enums [--check]|wit [--check]|phoenix [--check]|discord-types <openapi.json>|discord-api <openapi.json>>",
        create::sdk,
    ),
    (
        "sideload",
        "sideload --ipa <IPA> --bundle-id <id> [--device <udid>] [--profile <mobileprovision>] | sideload inspect <IPA>",
        sideload::run,
    ),
    (
        "sign",
        "sign [--key <pem>] [--changed] | --check",
        previous_versions::sign,
    ),
    (
        "repo",
        "repo <keygen [<dir>] | sign [--key <pem> | --keyless] [<dir>] | link --url <index.toml URL> [--public <pub> | --github <owner/repo>] [--name <name>]>",
        third_party::run,
    ),
    ("stage", "stage [--catalog] <directory>", stage::run),
    ("stand-in", "stand-in [--plugin <folder>]", stand_in::run),
    (
        "test",
        "test [<plugin folder>...] [--only rust,lua,native] [--remote] [--phoenix <PhoenixFatClient>] [--skip-signatures]",
        test::run,
    ),
    (
        "verify",
        "verify <file>... (checks a release file's GitHub build attestation)",
        attestation::run,
    ),
    (
        "vphone",
        "vphone <boot|status|install|launch|shell|push|pull|deploy> ...",
        vphone::run,
    ),
    (
        "watch",
        "watch (push edited plugins, deploy native edits; DEVICE=android for the emulator)",
        watch::run,
    ),
    (
        "wire-dump",
        "wire-dump [--device <udid>] <output directory>",
        device::wire_dump,
    ),
    (
        "wire-diff",
        "wire-diff [--before-batch <n>] [--after-batch <n>] <before.jsonl> [after.jsonl]",
        wire_diff::run,
    ),
    (
        "wire-words",
        "wire-words <batch.bin>... (batches as JSON lines, with full text and every word of viewMotion and other word lists)",
        wire_words::run,
    ),
    (
        "worker",
        "worker <build|deploy|migrate|secret|limits> ...",
        worker::run,
    ),
    (
        "yoga-cases",
        "yoga-cases <yoga/tests/generated> (turns Yoga's own generated tests into the table crates/yoga is tested with)",
        yoga_cases::run,
    ),
];

fn usage() -> ExitCode {
    let mut lines = vec!["usage: astral <command>".to_owned()];
    lines.extend(COMMANDS.iter().map(|(_, usage, _)| format!("  {usage}")));
    eprintln!("{}", lines.join("\n"));

    ExitCode::from(2)
}

#[allow(deprecated)]
fn install_ring_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn note_build() {
    if let (Ok(note), Ok(digest), Ok(tool)) = (
        std::env::var(astral_launcher::NOTE),
        std::env::var(astral_launcher::DIGEST),
        std::env::current_exe(),
    ) && let Err(error) = astral_launcher::write_note(note.as_ref(), &tool, &digest)
    {
        eprintln!("Failed to note what astral was built from in {note}: {error}");
    }
}

fn main() -> ExitCode {
    astral_data::give_to_tools();
    install_ring_provider();
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    let Some(name) = arguments.first() else {
        return usage();
    };

    let Some((_, _, run)) = COMMANDS.iter().find(|(command, _, _)| command == name) else {
        return usage();
    };

    note_build();

    match run(&arguments[1..]) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astral {name}: {error}");
            ExitCode::FAILURE
        }
    }
}
