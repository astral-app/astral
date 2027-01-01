# syntax=docker/dockerfile:1.7
FROM rust:1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache musl-dev
WORKDIR /repo
COPY vendor/serenity vendor/serenity
COPY crates/search-rank crates/search-rank
COPY keys/plugin-signing.pub keys/plugin-signing.pub
COPY apps/bot apps/bot
RUN cargo build --release --locked --manifest-path apps/bot/Cargo.toml

FROM scratch
COPY --from=build /repo/apps/bot/target/release/astral-bot /astral-bot
USER 65532:65532
ENTRYPOINT ["/astral-bot"]
