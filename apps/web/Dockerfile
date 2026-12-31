# syntax=docker/dockerfile:1.7
# Unpacks the website bundle CI built from this commit's inputs, and compiles it here when there is
# none. The production deploy runs it with a fresh clone as context:
#   docker build -f apps/web/Dockerfile --target runtime --output type=local,dest=<dir> .
# <dir> receives everything the server needs and no source: what `vite build` writes to dist, the
# serve script bundled into scripts/ and the production node_modules. Run it from <dir>:
# bun scripts/serve.js. Accounts and sync live in the astral-api worker (apps/service).

FROM oven/bun:1.4.4-debian@sha256:93d5032fe06d163427822dc1598f420363759bb18155c9cc90eb1be05a64a19e AS bun

FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 AS build

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    ASTRAL_TOOLS_CACHE=/opt/tools \
    PATH=/opt/cargo/bin:$PATH

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git zstd

COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun

WORKDIR /repo
COPY . .

RUN --mount=type=cache,id=astral-web-target,target=/repo/target \
    --mount=type=cache,id=astral-web-site-target,target=/repo/crates/site/target \
    --mount=type=cache,id=astral-web-cargo-registry,target=/opt/cargo/registry \
    --mount=type=cache,id=astral-web-cargo-git,target=/opt/cargo/git \
    --mount=type=cache,id=astral-web-tools,target=/opt/tools \
    bun apps/web/deploy/bundle.ts fetch /out \
    || { rm -rf target/studio target/og /out \
        && apt-get install -y --no-install-recommends build-essential clang pkg-config libssl-dev libsqlite3-dev fonts-dejavu-core \
        && curl --fail --silent --show-error --location https://sh.rustup.rs -o /tmp/rustup.sh \
        && sh /tmp/rustup.sh -y --no-modify-path --profile minimal --default-toolchain none \
        && rustup toolchain install \
        && rustup target add wasm32-wasip1 \
        && printf '#!/bin/sh\nexec cargo "$@"\n' > /usr/local/bin/whizzler \
        && chmod +x /usr/local/bin/whizzler \
        && cargo astral website bundle /out; }

FROM scratch AS runtime
COPY --from=build /out/ /
