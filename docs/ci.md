# CI

## Merge queue

`ci.yml` also runs on `merge_group`. With the repository variable `MERGE_QUEUE` set to `true`, pull requests run the fast checks (lint, the Rust tests the change affects, the CLI) and skip the native builds; the queue builds the Android library and module and the iOS tweak once per batch before it merges. `ci.yml` has no job that sums up the others, because every reader looks at the whole run and such a job only waited for a computer. A required check needs one again, so add it before you turn the queue on in the `main` ruleset, then set the variable. Without it, pull requests keep building everything.

On `main`, a run compares with the newest commit whose CI passed, not with the push before it. A newer push cancels a waiting run, so the commit before may never have been tested.

## Betas

A push to `main` starts its beta right away, next to CI, unless the last beta is under an hour old. `release.yml` opens a draft release for that exact commit, the iOS, Android and tools jobs add their own files to the draft, and `tested` waits for the commit's CI. Only then does `publish` tag the commit, attest the files and make the draft public, so a beta that is dropped leaves no tag behind. When CI or a build fails, `discard` deletes the draft. The hourly schedule releases the newest commit on `main` whose CI passed.

A beta needs a user-facing change and a changed file that the phone apps or the command line tools are made of, or a newly pinned Discord (`.github/actions/app-changes`). Addons, the website and the servers go live through their own workflows, so a change to them alone cuts none; its notes wait for the next beta.

A merge that changes an addon leaves it unsigned for a few minutes. The Rust tests sign their own copies with a test key, so such a commit still passes, but `beta.yml` runs `astral sign --check` first and never ships it. The Catalog workflow signs the addons, checks every signature, pushes the commit, and starts CI and the beta for it.

`publish` runs on GitHub: it only moves files, and the homelab's upload took 383 to 565 s where GitHub took 194 s. The homelab does the compiling.

## Runners

GitHub-hosted jobs take their label from `LINUX_RUNNER` (default `ubuntu-latest`) and `ARM_RUNNER` (default `ubuntu-24.04-arm`). To move them to Ubicloud, install the Ubicloud GitHub App on the organization and set `LINUX_RUNNER` to `ubicloud-standard-4` and `ARM_RUNNER` to `ubicloud-standard-4-arm`; unset them to go back. Releases stay on Avrea.

## CI images

Jobs in a container run in the images `ci-image.yml` builds. `.github/ci-image/images.toml` pins them by digest and names the Rust nightly they hold; `changes` and `runners.yml` read it. The picker downloads the file and checks it out when that fails, and a picker that breaks altogether hands out a GitHub runner, so choosing one never fails a run. A change to the Dockerfile, which every toolchain bump makes, builds new images and commits their digests to `main` about twenty minutes later. Until then CI warns that the image and `rust-toolchain.toml` disagree, and each job downloads the compiler.

The CI image is pushed with zstd layers, which the runners' Docker unpacks several times faster than gzip. Lazy pulling (eStargz, SOCI) needs a snapshotter that GitHub's runners do not have, and runners with a persistent disk need a provider that keeps one per runner, which neither GitHub nor Ubicloud offer for public labels.

## Warm caches

CI also runs on main every night at 02:07 UTC. A scheduled run is a full run, like a push to main, and is trusted to write mbx's shared object cache and the finished `target` folders, so the first pull requests of the day start from what was built against the current dependencies and toolchain, and main's cache entries never age out of the Actions cache's seven-day eviction. A warm `target` baked into the container image would go stale on every `Cargo.lock` change and add gigabytes to every pull of the image; the Actions cache keeps the same work without either cost.

The Rust test build normally runs on the homelab, which saves nothing to GitHub's cache. A hosted build that stops because the homelab took over deletes its `target` folder first, so nothing stores a half-finished build: an entry can't be replaced, and pull requests would start from it until the next dependency change. When main has no `whizzler-target-tests-<digest>` entry for the current dependencies and the homelab builds the tests of a push, that run starts `caches.yml`, which builds the tests on a GitHub runner once and saves them, so a pull request that misses the homelab starts from that entry.

`caches.yml` runs twice a day. It deletes the caches of closed pull requests and all but the newest three CLI copies and the newest of each Whizzler and mbx entry on main, because GitHub evicts everything beyond 10 GB, and it fails when main lacks a cache that pull requests start from.

## Whizzler

CI compiles Rust with Whizzler, which replaces LLVM with its own code generator. `.github/actions/whizzler` puts it on the `PATH`: `revision` names a commit of [castdrian/whizzler](https://github.com/castdrian/whizzler), the fork whose `astral` branch adds what astral needs, and `install.sh` builds it for the nightly in `rust-toolchain.toml`. A change to any of them makes a new compiler. Never force-push that branch past a commit `revision` has named: GitHub can drop commits no branch holds, and older releases could not be built again. The homelab keeps compilers and compiled crates in `/astral-cache/whizzler`. A GitHub runner takes the compiler from the Actions cache, and with it the `target` folder a job of the same name saved on `main` through `keep-target`: once per dependency change, like the objects below. `CARGO_UNSTABLE_CHECKSUM_FRESHNESS` lets Cargo compare the contents of files instead of their dates, which every checkout renews. After an edit in core the Android library took 27 s on a GitHub runner that way, and 242 s from nothing. Whizzler's own crate cache could not do that: a job that started from it was as slow as one without. Each stored copy of the compiler carries the number of the run that saved it, because a job that is cancelled while it saves blocks its name for good. Stored build folders name the copy they were made with, as another copy would compile everything in them again.

The Rust lint stays on Cargo and mbx. Checks generate no code, so Whizzler has nothing to speed up there.

Release builds of the phone apps use Whizzler too, with its link-time optimisation over the whole library. Its code [runs the Lua VM at least as fast as LLVM's and makes smaller apps](benchmarks/whizzler.md). `repo::compiler` picks by profile: `ci`, `dev` and `swap` phone builds compile crate by crate, `release` and `device` use what the one line `repo::OPTIMISED_COMPILER` names, and moving that line back to `LLVM` is enough to release with LLVM again. The website, the servers, the editor extension, the author tools attached to each release, Miri and the fuzz targets go through Cargo. Every night `llvm-tests` runs the whole Rust test suite through Cargo, because those are compiled with LLVM.

`crates/tools-build/whizzler.toml` lists the toolchains Whizzler supports, and `astral toolchain bump` moves the pin only to a nightly on that list. Update the list together with `revision`.

## Shared build cache

mbx caches C code, the build of Whizzler and the release builds. Its steps key their GitHub objects cache with `.github/actions/deps`: a digest of `rust-toolchain.toml`, the external packages in `Cargo.lock` and the mbx version in `.github/ci-image/Dockerfile`, then the job. Every workflow asks for that mbx version; a test compares them. A version bump of astral's own crates leaves the digest alone, so an entry is saved once per dependency change instead of after every beta, and the jobs that hit it skip a 2 GB upload. A job whose own entry is missing restores its own newest entry for the same toolchain, then the CLI's, so after a dependency change it compiles only what the change touches, and a toolchain bump never restores objects built by the old compiler. Two runs can save the same new entry at once; the later one fails to save, and `continue-on-error` keeps that from failing the job. The Rust lint and test builds share a `mbx-tests` key of their own.

`MBX_REMOTE_URL` turns on the remote `astral/shared` namespace. It stays unset: reading objects one by one from R2 took 2272 s where the same build took 164 s without it.

## Homelab runner

The homelab runs one job at a time, so only `cli` and `rust-build` in CI ask for it. Each reserves it for that one job, never for a whole run. The iOS and Android builds of a beta run on GitHub: they take about ten minutes on either, and on the homelab they made every other run wait for its Rust tests, which it compiles in 2 minutes instead of 20. Everything else in CI, and every small workflow, runs on GitHub. There `rust-build` compiles and runs all Rust tests in one job and uploads nothing. On a GitHub runner it archives the tests instead and the `rust` shards run them. The phone comparison and the studio's lessons need the CLI and no tests, so `parity` runs them on GitHub as soon as the CLI exists.

The picker (`runners.yml`) waits for a busy homelab, up to 1 minute for `cli` and 45 seconds for `rust-build`. Then the hosted test build starts, and `rust-turn` keeps the place in line for 12 more minutes. When the homelab is granted before the archive of tests exists, `rust-turn` leaves the artifact `homelab-builds-rust`, `rust-homelab` builds and runs the tests there, and the hosted build sees the artifact and stops itself, since GitHub can't cancel a single job. The picker asks every 10 seconds, gives up after three answers without a runner, and logs what it saw.

astral's service keeps the line (`POST /v1/runners`, see [service.md](service.md#homelab-runners)): jobs on `main` go first and the rest follow in the order they asked. A run proves itself with GitHub's identity token, so nobody else can take a place, and nothing has to be cleaned up when a run is cancelled. When the service does not answer, the job runs on GitHub.

The homelab is a laptop processor with two fast cores and 8 GB of memory, so its tests get help. Their temporary files live in memory (`TMPDIR=/test-files`): a test of the simulated phone calls `fsync` thousands of times, and on the disk that took half of its 8.7 seconds. Every test that passes leaves a record of the files it read in `/astral-cache/passed-tests`. The next run looks all records up at once, leaves those tests out through a nextest configuration of its own, and starts the tests that usually take longest first (`crates/start/src/remembered.rs`). `/astral-cache/target/rust-tests` keeps the last build. Over 40 GB, astral's own crates that no build touched for two days go, and over 60 GB the whole folder does.

mbx cleans its cache up after builds on the homelab. `MBX_TARGET_KEEP` keeps it away from `/astral-cache/target`, where the Rust tests' last build lives.

## Testing unfinished work on the homelab

`whizzler astral test --remote` runs the Rust tests a change can break on the homelab, without a commit or a push to GitHub. It sends the working folder over SSH as a commit no branch holds, compiles it in the CI image and shows the results here. Name the machine once with `git config astral.remote <user@host>`; it needs Docker and the runner's folder in `~/.local/share/astral-runner`.

The run pauses while the runner works on a CI job, and it is the first to be stopped when memory runs out. A new run replaces the one before it. It starts from CI's last build in a target folder of its own and shares the remembered tests, so a test that passed here is skipped by CI when its program comes out the same.

## The astral CLI

`cli.yml` builds the CLI for every push to `main` right away, outside the CI queue, so website deploys and betas find it while CI still waits for the push before. CI looks for a stored build first. When there is one, it starts no build job and every job takes the stored copy itself (`.github/actions/shared-cli`); otherwise it calls the same workflow and its jobs take the copy that workflow built. A job whose stored copy has been deleted in between compiles its own.

`.github/actions/cli-key` names a build of the CLI after everything it is compiled from. CI, releases, deploys and nightly use the same name, so a build any of them stored is found by the others. On the homelab the CLI also stays on disk with its checksum, and the next job there copies it instead of downloading it. The job that decides on a beta takes any recent build of `main` (`recent: "true"`), so it never waits for a compiler. When no build is found or running, a job first stores a claim in the Actions cache under the CLI's key, and `cli.yml` does the same (`.github/actions/cli-claim`). A cache entry can't be replaced, so only one job's claim counts. The claim names a run and a runner. The others wait for that job for up to 25 minutes. The homelab never waits: it compiles the CLI in under two minutes, and waiting there would hold up everyone else. When it ends without a build, the first job to notice claims the build in its place. A job that compiles anyway keeps looking for a stored copy and stops when one appears. The `astral-cli` action compiles inside the CI image when its own glibc is newer, so every runner can use the result; for that, jobs with this action need `packages: read`. Without the image it builds on the runner and stores the result under that glibc's version, for jobs on such a runner only. A commit a workflow pushed starts no build of its own, so its jobs wait for the build of the commit before it. On a pull request the editor extension's checks wait for the CLI that pull request's own CI run builds; jobs that sign or publish never run for a pull request, and only look at builds of `main`.

## The starter

Compiling the CLI takes minutes, and the jobs that check Rust code need only two of its commands. `crates/start` holds those two, `lint --only rust` and `test --only rust`, and depends on none of astral's other crates, so it compiles in well under a minute. `astral` calls the same functions. `.github/actions/starter` takes a stored copy or compiles one, and `rust-lint`, `rust-build` and the `rust` shards use it instead of waiting for the CLI. A test fails when the starter gets one of astral's other crates or when one of these jobs waits for the CLI again.

## Author tools

`author-tools.yml` builds `astral` and `astral-dev` for Linux on x86_64 and ARM and for macOS after each push, which keeps its caches warm. The Linux jobs also create, lint and test an addon with what they built. There is no Windows build: astral leans on Unix files and processes from its first crates on, and the Linux build runs in WSL. A beta calls the same workflow for its exact commit with its version stamped into `version.txt`, so the files it attests are the ones that commit builds. When one of them fails, the beta ships without it.

## Website tests

`Lint and test` also runs the website's Bun tests with `astral test --only web`. They need no engine build: a test that would load one replaces it. Each file runs in a process that shares nothing with the others, so their order never matters.

## Editor extension

`vscode.yml` tests and packages the VS Code extension. On `main` it then publishes the package to the VS Code Marketplace and Open VSX, each in its own job, and does nothing when that version is already there. A new version is a higher `version` in `apps/vscode/package.json` and an entry in its `CHANGELOG.md`.

Publishing stays off until the repository variable `PUBLISH_EXTENSION` is `true`. It needs the publisher `astral-app` in the Marketplace and the namespace `astral-app` in Open VSX, and the secrets `VSCE_PAT` and `OVSX_PAT` in the environment `extension-stores`.

## Nightly Rust tests

A test whose name starts with `nightly_` runs only in the nightly CI run on `main`, where `ASTRAL_NIGHTLY_TESTS=1` is set. The simulated phone's bug finder uses it: a change hunts each planted bug from one starting point, the night from all five. The log names every test that nextest counts as slow.

## Crates outside the workspace

The account server (`apps/service`), the crash server (`apps/crash-intake`), `crates/catalog`, `crates/lint`, `crates/site` and `crates/studio-projects` have their own lockfiles, so `astral test --only rust` never sees them. The `standalone` job tests each one whose files, local crates or lockfile changed and compiles both servers for `wasm32-unknown-unknown`. The nightly run on `main` tests all five.

## Phone apps

CI builds the iOS tweak and the Android module only when a file they are made of changed: their crates (read from the manifests with `cli-key/closure.rs`), the assets and SDK files those crates embed, the packaging code, the build settings, the CI images, or the jobs themselves. The nightly run on `main` always builds both. The list is `.github/actions/app-changes/inputs`, and betas read the same one. `ci_builds_the_phone_apps_for_every_file_compiled_into_them` fails when an embedded file is missing from it.

A beta's phone builds keep no build cache. Three warm builds took as long as cold ones, since the whole-program optimisation at the end runs every time, and storing 1.9 GB pushed out the caches other jobs use.

## Android native library

`android-core` builds the native library for `arm64-v8a` only and packages it into `astral-module-android` in the same job. GitHub never builds x86_64; `astral android-core --abi x86_64` still builds it locally.

Linker flags for the library belong in `apps/android/native/build.rs`. In `RUSTFLAGS` they are part of every crate's cache key: one new linker flag there made every CI run compile all 380 crates again, four minutes each, until the cache got a new name.

## Discord builds for releases

Releases patch the last Discord build that passed astral's compatibility scan, not the newest upload. `packages/release/discord-ios.toml` names the iPhone build and `discord-pin.yml` moves it. `packages/release/discord-android.toml` names the Android build; the compatibility scan moves it with `astral android pin` when a newer alpha is supported, and `astral android download --channel pinned` downloads it. To ship a build the scan refused, edit `version` by hand. The scan never moves it back. Android refuses to install an older Discord over a newer one, so a lower number only helps new installs until the next build passes.

The scan also measures the code that builds each Discord screen named in `packages/release/checked-screens.toml`. When Discord rebuilds one, by more than 10% of its code, the build isn't pinned until someone has opened that screen on a phone and added the build and size the report names.

## Stopping astral on a broken Discord build

`packages/catalog/index.toml` can tell astral to leave a Discord build alone until a fixed release is out. Replace `passive = []` under `[compatibility]` with one entry per build, and let the Catalog workflow sign it:

```toml
[[compatibility.passive]]
phoenix = "A1B2C3D4-0000-0000-0000-000000000000"
reason = "Chats stay blank on 361.0"

[[compatibility.passive]]
android = 361042
reason = "Discord crashes on launch"
```

`phoenix` is the image UUID of the iPhone build's Phoenix framework, `android` the version code of the Android build. On such a build astral installs none of its Phoenix hooks and logs the reason. The newer of the saved and the bundled catalog decides, and a launch that follows a failed one fetches the catalog first, so the next launch has it.

## Release natives

With `ASTRAL_RUST_PROFILE=release` the iOS dylib and the Android library rebuild the standard library (`-Zbuild-std=std,panic_abort`) with `-Cpanic=immediate-abort`, so no panic formatting or unwinding code ships. That took the stripped iOS dylib from 13,566,000 to 12,924,880 bytes (−4.7%). A panic then traps at once; the crash handler still records the faulting address. `ASTRAL_PREBUILT_STD=1` builds against the prebuilt standard library instead.

The packages carry the Android library stripped. The unstripped one stays in the `astral-android-symbols` artifact of the release run for 90 days, next to `astral-ios-symbols`. `astral android symbolicate --library libastral.so report.txt` adds function names and lines to a crash report, and refuses a library whose build id differs from the one in the report. Without `--library` it reads the library in `target`. When a library has no line tables, as when Whizzler optimised it, a frame gets only the function's name, from the symbol table. Release libraries come from LLVM and have both.

Release compiles (`artifacts.yml`'s `deb` and `android` jobs) keep mbx's object cache and the Pluto archives in the Actions cache, which Avrea serves from a proxy on its runners, so a release only recompiles what changed since the last one. Avrea's persistent disks would keep the whole `target` directory instead; they are a paid repository setting and stay off.

A beta packs only the files of the IPA that changed: it downloads the newest release and takes over the packed form of every file with the same contents (`astral build-ipa --packed-from`). Without that download, or for a new Discord build, it packs everything itself and the result is the same.

Published libraries carry their dependency list in the `.dep-v0` section, in cargo-auditable's format, so `cargo audit bin` can read it. `astral` writes that list itself and the library's build script embeds it. `cargo auditable` would wrap the compiler, and mbx caches nothing behind a wrapper.

## Android updates without Discord

`astral android build --separate-part` puts astral's library and files into an APK of their own, `astral.apk`, that installs beside Discord's. Only the small loader stays in Discord's main APK. The build also writes `astral-android-part.apk` and `astral-android-part.json` for the release. A phone with such an app reads the description of a new version first. When its `foundation` is the one the phone has, astral downloads only the part and hands it to Android, which replaces it and keeps the rest. The foundation is a hash of Discord's patched files and the loader, so a new Discord build or a changed loader still needs the whole download. New addon links and the slim build do not change it.

Releases are built that way only while the repository variable `ANDROID_SEPARATE_PART` is `true`. Apps installed before that need the whole download once.

## Open tables on iOS

`astral build-ipa --open-tables` renames the `__DATA_CONST` segment of Discord's Phoenix framework to `__DATA_ASTRAL` and drops the flag that has dyld make it read-only after loading. astral then replaces the two entries it needs in Phoenix's own tables as soon as the framework loads, instead of searching memory for the objects that use them. An app built without the option works as before. Releases use it while the repository variable `IOS_OPEN_TABLES` is `true`. It was tried on iOS 27.2 with Discord 361.0: the framework loads, and astral is in place about 0.14 seconds after the framework, before Discord draws its first screen. The memory search took 0.3 to 1.2 seconds there and sometimes missed that screen. To go back, delete the variable.

## Nightly

`nightly.yml` fuzzes, mutates, proves and sanitises what a pull request has no time for. It runs on GitHub's runners, side by side: the homelab takes one job at a time, so the nightly would hold up CI for hours there. All fuzz targets build once in one job, run three at a time for ten minutes each and grow the inputs earlier nights found. Those inputs are kept as the `fuzz-corpora` artifact for 90 days, shrunk before each run to the ones that still reach something new; in the Actions cache they were gone by the next night. The compiled output is kept as an artifact for three days instead of in the Actions cache: it is 1.2 GB packed, the cache has room for 10 GB in all and is full, and mbx saves its own cache only after a push. The studio's frame check reads the cache the website deploys save. Mutation testing writes a fifth of all deliberate mistakes (about 5,100) into one build, each behind a switch, then runs only the tests that reach a mistake with that one switched on (`astral mutants`). On a Mac that built in two minutes and tried 3,400 in the next ten; `cargo mutants` builds again for every mistake and managed about 200 per job in two and a half hours. Every mistake comes up once in five nights. Mistakes in constants can't be switched and are listed as `elsewhere.txt`. The last job opens one issue when anything failed, updates it every night and closes it once every job passes. `Compare the CI image with the toolchain` fails when the containers hold another nightly than `rust-toolchain.toml`.

The homelab fuzzes as well, but only in its spare time. `Fuzz in the homelab's spare time` asks for the machine with `spare: true`, which puts it behind every other job, and keeps its own corpora and build in `/astral-cache`. While it runs, it asks `GET /v1/runners` every 15 seconds how many jobs wait. As soon as one does, it stops and keeps what it found so far, so the next night goes on from there.

## A second address for the catalog

Some networks block `astral.llc`. Every catalog run therefore also replaces the branch `catalog-copy` with the published `catalog` folder, which GitHub serves from `raw.githubusercontent.com`. astral asks there only when `astral.llc` sends no catalog with astral's signature, and accepts nothing from there that the signature does not cover. Themes are single files without a signature of their own, so the signed index lists their `sha256`. Ratings, install counts, sync and the pictures of emoji packs have no second address.

**Look for bugs in every addon** runs the simulated phone's bug finder on each plugin in `packages/addons/plugins`, a thousand tries each: Discord events, settings, system events, made-up web answers, taps, and messages that are on the screen but not in Discord's store yet. Each new way to make one fail becomes one issue with the label `bug-finder`, its steps and, where one can be written, a test that repeats it. At most ten are opened per night. An open issue, or one closed as not planned, is not reported again. To try one here: `HUNT=<folder> TRIALS=1000 cargo nextest run -p astral-phone --test phone hunt::released --run-ignored all --no-capture`.

## Website

`deploy.yml` builds the website on GitHub (`astral website bundle`) and stores it in the `astral-ci-cache` bucket under a hash of everything the site is built from (`bun apps/web/deploy/bundle.ts digest`, which also runs on the server, where there is no Rust yet). The API worker serves only that folder, at `https://api.astral.llc/v1/website/<hash>.tar.zst`. The production server still runs `apps/web/Dockerfile`, which unpacks the bundle for its commit and compiles the site itself when there is none after fifteen minutes. One bundle builds at a time, and only the newest waiting push builds next. A run skips its deploy when main has moved on to a commit without a bundle; that commit's own run deploys it. Commits a workflow pushes start no other workflow, so the release and the catalog signer start `deploy.yml` themselves.

The same bundle can also run on Cloudflare, without a server of its own. `scripts/cloudflare-files.ts` adds what Cloudflare needs to the built files: `_headers`, `_redirects`, the 404 pages and a second copy of every page for its address without the slash. Cloudflare then answers from the files alone. Only the engine goes through a small Worker (`apps/web/worker`), which sends a returning browser just what changed. The repository variable `WEBSITE_ON_CLOUDFLARE` picks where `deploy.yml` puts the site. Before setting it to `true` for the first time:

1. GitHub Pages answers some addresses of `astral.llc`, and a Worker on `astral.llc/*` would hide them. In the zone's Workers Routes, add these routes with no Worker: `astral.llc/catalog/*`, `astral.llc/repo/*`, `astral.llc/app-repo.json`, `astral.llc/favicon.svg` and `astral.llc/icon.png`, and any other address the zone's rules send there.
2. Check that the token in the `servers` environment may edit Workers Scripts and the Workers Routes of `astral.llc`.
3. Set the variable, start `deploy.yml` and open `/`, `/studio`, `/addons/plugins?q=translate`, `/catalog/index.toml` and `/repo/release.json`.

To go back, delete the route `astral.llc/*` and the variable. The server still holds its last deploy.

The studio's simulator takes most of a website build, so it is stored on its own too, under a hash of everything it is compiled from (`astral website simulator digest`). An update that leaves those files alone unpacks it instead of compiling it. The list of sources is checked after every real build: `astral website simulator check` reads the files the compiler used, and a simulator made of a file the list lacks is not stored.

## Replacing the Android signing key

Android installs an update only when the same key signed it. If that key is lost or leaks, everyone would have to uninstall astral and sign in again, unless the old key has signed a proof that another key takes over. That proof needs the old key, so make it before anything happens.

1. On a computer you trust, set `ASTRAL_ANDROID_SIGNING_KEY` and `ASTRAL_ANDROID_SIGNING_CERTIFICATE` to the release key and run `cargo astral android spare-key <empty directory>`. It writes a spare key, its certificate and `android-replacement-proof.bin`.
2. Store the three files offline, away from the current key. They do nothing until a release uses them.

Releases keep their v2 signature. Switch only in an emergency: Google advises against replacing a key on Android 12 and older, and people who have not updated yet can still be given a file signed with the old key.

To switch, put the spare key and certificate into the two secrets, as base64, and the proof into `ASTRAL_ANDROID_REPLACEMENT_PROOF`. Pass that secret on in `beta.yml`, `release.yml` and `artifacts.yml` next to the other two. Then replace `RELEASE_CERTIFICATE` in `crates/devices/src/android.rs` with the new certificate's SHA-256, and add it to `apps/web/public/.well-known/assetlinks.json`. Releases then carry a v3 signature with the proof. The proof leaves the old key only the right to hand its data over, so a phone that has the new key refuses a file signed with the old one.
