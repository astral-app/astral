ARG LLVM_VERSION=21
ARG LLVM_KEY_FINGERPRINT=6084F3CF814B57C1CF12EFD515CF4D18AF4F7421
ARG ANDROID_NDK=27.3.13750724
ARG ANDROID_NDK_RELEASE=r27d
ARG ANDROID_NDK_SHA1=22105e410cf29afcf163760cc95522b9fb981121
ARG NODE_VERSION=22.23.5
ARG NODE_SHA256=cdeb8670a0c81f51b4dc4ac61919f9b1ad917b304bf8221eb939570663d240f8
ARG MBX_VERSION=1.31.0
ARG MBX_SHA256=f692bf576fdcf0d9e98e0f2b2bd6fb6236c452556646b9b782feeb244f388f4d

FROM ubuntu:24.04 AS base

ARG NODE_VERSION
ARG NODE_SHA256
ARG MBX_VERSION
ARG MBX_SHA256

ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:${PATH}

RUN apt-get update -qq \
    && apt-get install -y --no-install-recommends \
        ca-certificates curl gnupg git jq zip unzip xz-utils make build-essential pkg-config \
        mold \
    && rm -rf /var/lib/apt/lists/* \
    && git config --system --add safe.directory '*'

RUN curl --fail --silent --show-error --location https://sh.rustup.rs -o /tmp/rustup.sh \
    && sh /tmp/rustup.sh -y --no-modify-path --profile minimal --default-toolchain stable \
    && rustup component add clippy rustfmt \
    && chmod -R a+rwX /opt/rustup /opt/cargo \
    && rm /tmp/rustup.sh

RUN curl --fail --silent --show-error --location \
        "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" -o /tmp/node.tar.xz \
    && echo "${NODE_SHA256}  /tmp/node.tar.xz" | sha256sum -c - \
    && tar -xJf /tmp/node.tar.xz -C /usr/local --strip-components=1 \
    && rm /tmp/node.tar.xz

RUN curl --fail --silent --show-error --location \
        "https://github.com/jdx/mr-boxington/releases/download/v${MBX_VERSION}/mbx-x86_64-unknown-linux-gnu.tar.gz" -o /tmp/mbx.tar.gz \
    && echo "${MBX_SHA256}  /tmp/mbx.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/mbx.tar.gz -C /usr/local/bin mbx \
    && rm /tmp/mbx.tar.gz

FROM base AS ios

ARG LLVM_VERSION
ARG LLVM_KEY_FINGERPRINT

ENV IOS_TOOLCHAIN=/opt/ios-toolchain

RUN rustup target add aarch64-apple-ios && chmod -R a+rwX /opt/rustup

RUN curl --fail --silent --show-error --location https://apt.llvm.org/llvm-snapshot.gpg.key -o /tmp/llvm.asc \
    && gpg --show-keys --with-colons /tmp/llvm.asc | grep -q "^fpr:::::::::${LLVM_KEY_FINGERPRINT}:$" \
    && install -m 0644 /tmp/llvm.asc /etc/apt/trusted.gpg.d/apt.llvm.org.asc \
    && echo "deb http://apt.llvm.org/noble/ llvm-toolchain-noble-${LLVM_VERSION} main" > /etc/apt/sources.list.d/llvm.list \
    && apt-get update -qq \
    && apt-get install -y --no-install-recommends "clang-${LLVM_VERSION}" "lld-${LLVM_VERSION}" "llvm-${LLVM_VERSION}" \
    && rm -rf /var/lib/apt/lists/* /tmp/llvm.asc

COPY ios-toolchain /opt/ios-toolchain

FROM base AS android

ARG ANDROID_NDK
ARG ANDROID_NDK_RELEASE
ARG ANDROID_NDK_SHA1
ARG LLVM_VERSION
ARG LLVM_KEY_FINGERPRINT

ENV ANDROID_NDK_HOME=/opt/android-sdk/ndk/${ANDROID_NDK} \
    ANDROID_NDK_LATEST_HOME=/opt/android-sdk/ndk/${ANDROID_NDK}

RUN curl --fail --silent --show-error --location https://apt.llvm.org/llvm-snapshot.gpg.key -o /tmp/llvm.asc \
    && gpg --show-keys --with-colons /tmp/llvm.asc | grep -q "^fpr:::::::::${LLVM_KEY_FINGERPRINT}:$" \
    && install -m 0644 /tmp/llvm.asc /etc/apt/trusted.gpg.d/apt.llvm.org.asc \
    && echo "deb http://apt.llvm.org/noble/ llvm-toolchain-noble-${LLVM_VERSION} main" > /etc/apt/sources.list.d/llvm.list \
    && rm /tmp/llvm.asc

RUN apt-get update -qq \
    && apt-get install -y --no-install-recommends cmake ninja-build \
        "clang-${LLVM_VERSION}" "clang-tools-${LLVM_VERSION}" "llvm-${LLVM_VERSION}" \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add aarch64-linux-android x86_64-linux-android \
    && chmod -R a+rwX /opt/rustup

RUN curl --fail --silent --show-error --location \
        "https://dl.google.com/android/repository/android-ndk-${ANDROID_NDK_RELEASE}-linux.zip" -o /tmp/ndk.zip \
    && echo "${ANDROID_NDK_SHA1}  /tmp/ndk.zip" | sha1sum -c - \
    && mkdir -p /opt/android-sdk/ndk \
    && unzip -q /tmp/ndk.zip -d /tmp/ndk \
    && mv "/tmp/ndk/android-ndk-${ANDROID_NDK_RELEASE}" "${ANDROID_NDK_HOME}" \
    && rm -rf /tmp/ndk.zip /tmp/ndk
