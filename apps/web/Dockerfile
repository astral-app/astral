# syntax=docker/dockerfile:1.7
# Builds the website's static bundle and server, with the studio, playground and site wasm compiled
# from this commit. The production deploy runs it with a fresh clone as context:
#   docker build -f apps/web/Dockerfile --target runtime --output type=local,dest=<dir> .
# <dir> receives everything the server needs and no source: what `vite build` writes to dist, the
# migrate and serve scripts bundled into scripts/, the drizzle migrations and the production
# node_modules. Run it from <dir> with an .env beside it: bun scripts/migrate.js && bun scripts/serve.js

FROM oven/bun:1.4.4-debian@sha256:93d5032fe06d163427822dc1598f420363759bb18155c9cc90eb1be05a64a19e AS bun

FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 AS toolchain

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    ASTRAL_TOOLS_CACHE=/opt/tools \
    PATH=/opt/cargo/bin:$PATH

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git build-essential clang pkg-config \
        libssl-dev libsqlite3-dev fonts-dejavu-core \
    && rm -rf /var/lib/apt/lists/*

# The toolchain rust-toolchain.toml pins, plus the WASI target the studio builds for.
COPY rust-toolchain.toml /tmp/toolchain/
RUN curl --fail --silent --show-error --location https://sh.rustup.rs -o /tmp/rustup.sh \
    && sh /tmp/rustup.sh -y --no-modify-path --profile minimal --default-toolchain none \
    && cd /tmp/toolchain && rustup toolchain install && rustup target add wasm32-wasip1 \
    && rm -rf /tmp/rustup.sh /tmp/toolchain

COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun

FROM toolchain AS build

WORKDIR /repo
COPY . .

# The site's vite plugins build missing wasm and link cards through `cargo astral`; clearing their
# outputs from the cached target makes them rebuild from this commit, incrementally.
RUN --mount=type=cache,id=astral-web-target,target=/repo/target \
    --mount=type=cache,id=astral-web-site-target,target=/repo/crates/site/target \
    --mount=type=cache,id=astral-web-cargo-registry,target=/opt/cargo/registry \
    --mount=type=cache,id=astral-web-cargo-git,target=/opt/cargo/git \
    --mount=type=cache,id=astral-web-tools,target=/opt/tools \
    rm -rf target/studio target/og \
    && cd apps/web \
    && bun install --frozen-lockfile \
    && bun run build \
    && mkdir /out \
    && cp -a dist drizzle package.json bun.lock /out/ \
    && bun build scripts/migrate.ts scripts/serve.ts --target bun --outdir /out/scripts \
    && cd /out && bun install --production --frozen-lockfile

FROM scratch AS runtime
COPY --from=build /out/ /
