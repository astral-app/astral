---
name: astral-release
description: Cut an astral beta or publish addon updates. Use when releasing a v0.X.Y build, bumping a plugin or theme version, re-signing the catalog, or checking what a release published.
---

# Releasing

Versions are semver below 1.0: features and breaking changes bump the minor, everything else the patch.

## A beta

Betas are automatic: the hourly Beta workflow cuts one whenever `main` has user-facing commits (feat, fix, perf) since the last published release.

1. The version comes from the last published release, not from tags or `version.txt`: `cargo astral release --next` prints it and `--dry-run` previews the notes.
2. Beta hands that version to `release.yml`, which stamps it into the checkout, builds the Android module, the iOS tweak and the sideload IPA, and creates the `v0.X.Y` tag only when it publishes. A failed build leaves no tag or commit behind, and the next hour retries the same version.
3. After publishing, the release records the version in `version.txt` and the catalog on `main`.
4. Check the release with `gh release view v0.X.Y`. Releases are immutable once published, so fix mistakes in the next one. `release.yml` can be started by hand with a version, but never cut or tag one yourself.

## Addons

Addons ship through the signed catalog, not with the app. `cargo astral bump [--minor] <folder>`, then merge; the Catalog workflow signs changed addons and the catalog on `main`. With the key at hand, `cargo astral sign` and `cargo astral test --only lua` do the same locally.

## Rules

- Never regenerate a signing key; they are stored outside the repository.

Test: the release page lists the expected artifacts and the feeds offer the new version.
