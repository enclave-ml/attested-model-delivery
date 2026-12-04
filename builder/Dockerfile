# Android + Rust build environment for the pVM and PVC apps.
# Every version is pinned; change one only together with the image tag.
# The Android NDK and build tools exist only for x86_64 Linux.
FROM --platform=linux/amd64 eclipse-temurin:25-jdk-noble

ARG CMDLINE_TOOLS=17093898
ARG PLATFORM=35
# AGP 9.4 uses build tools 36.0.0. Builds run as the host's user, who cannot install them later.
ARG BUILD_TOOLS=36.0.0
ARG NDK=27.2.12479018
ARG CMAKE=3.22.1
ARG RUST=1.97.0

ENV ANDROID_HOME=/opt/android-sdk \
    ANDROID_NDK_HOME=/opt/android-sdk/ndk/27.2.12479018 \
    RUSTUP_HOME=/opt/rustup \
    PATH=/opt/cargo/bin:/opt/android-sdk/cmdline-tools/latest/bin:/opt/android-sdk/platform-tools:$PATH

RUN apt-get update \
 && apt-get install -y --no-install-recommends build-essential curl unzip git openssl ca-certificates python3 \
 && rm -rf /var/lib/apt/lists/*

RUN mkdir -p $ANDROID_HOME/cmdline-tools \
 && curl -fsSL -o /tmp/tools.zip https://dl.google.com/android/repository/commandlinetools-linux-${CMDLINE_TOOLS}_latest.zip \
 && unzip -q /tmp/tools.zip -d /tmp/tools && mv /tmp/tools/cmdline-tools $ANDROID_HOME/cmdline-tools/latest \
 && rm -rf /tmp/tools /tmp/tools.zip \
 && yes | sdkmanager --licenses > /dev/null \
 && sdkmanager --install "platforms;android-${PLATFORM}" "build-tools;${BUILD_TOOLS}" \
      "ndk;${NDK}" "cmake;${CMAKE}" "platform-tools" > /dev/null \
 && test -d "$ANDROID_NDK_HOME" \
 && chmod -R a+rX $ANDROID_HOME

RUN curl -fsSL -o /tmp/rustup-init https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init \
 && chmod +x /tmp/rustup-init \
 && CARGO_HOME=/opt/cargo /tmp/rustup-init -y --no-modify-path --profile minimal \
      --default-toolchain ${RUST} --target aarch64-linux-android \
 && rm /tmp/rustup-init \
 && chmod -R a+rX /opt/cargo /opt/rustup

# Caches live in named volumes mounted at /cache. These directories seed the volumes
# with permissions that let any user ID write to them.
RUN mkdir -p /cache/gradle /cache/cargo /cache/android /home/builder \
 && chmod 1777 /cache/gradle /cache/cargo /cache/android /home/builder
ENV HOME=/home/builder \
    GRADLE_USER_HOME=/cache/gradle \
    CARGO_HOME=/cache/cargo \
    ANDROID_USER_HOME=/cache/android

LABEL org.opencontainers.image.description="Android SDK ${PLATFORM}, NDK ${NDK}, CMake ${CMAKE}, JDK 25, Rust ${RUST}"
WORKDIR /src
