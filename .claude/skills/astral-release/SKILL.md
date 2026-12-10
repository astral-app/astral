---
name: astral-release
description: Cut an astral beta or publish addon updates. Use when releasing a v0.X.Y build, bumping a plugin or theme version, re-signing the catalog, or checking what a release published.
---

# Releasing

Versions are semver below 1.0: features and breaking changes bump the minor, everything else the patch.

## A beta

1. `cargo astral release` (or `--minor`, `--patch`; `--dry-run` previews) bumps the version and writes the notes.
2. Merge that change, then push the `v0.X.Y` tag. `release.yml` builds the Android module, the iOS tweak and the sideload IPA, publishes a pre-release and deploys the feeds.
3. Check the release with `gh release view v0.X.Y`: it carries the build artifacts only. Releases are immutable once published, so fix mistakes in the next one.

## Addons

Addons ship through the signed catalog, not with the app. `cargo astral bump [--minor] <folder>`, then merge; the Catalog workflow signs changed addons and the catalog on `main`. With the key at hand, `cargo astral sign` and `cargo astral test --only lua` do the same locally.

## Rules

- Never regenerate a signing key; they are stored outside the repository.

Test: the release page lists the expected artifacts and the feeds offer the new version.
