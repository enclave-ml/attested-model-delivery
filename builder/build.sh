#!/usr/bin/env bash
# Runs a build command in the builder image, with the enclosing git repository
# mounted and the current directory as the working directory.
#
#   build.sh [--keystore FILE] COMMAND...
#   ../builder/build.sh ./gradlew :app:assembleDebug   (from demo/)
#
# --keystore  debug keystore to sign with. Without it, the first build creates
#             one in the cache volume, and that one is reused afterwards.
#
# The image is built locally, from builder/ in enclave-ml/attested-model-delivery:
#   docker build --platform linux/amd64 -t android-builder builder
# BUILDER_IMAGE overrides the image. BUILDER_DOCKER_ARGS adds docker run flags,
# for example proxy settings.
set -euo pipefail

image="${BUILDER_IMAGE:-android-builder}"
keystore=""
if [[ "${1:-}" == "--keystore" ]]; then
    keystore="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
    shift 2
fi
[[ $# -gt 0 ]] || { sed -n '2,14p' "$0"; exit 2; }

root="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
workdir="/src/${PWD#"$root"}"

# GRADLE_OPTS turns off file watching: it fails under x86 emulation, and the container
# is gone after the build anyway.
args=(--rm --platform linux/amd64 --user "$(id -u):$(id -g)"
      -v "$root:/src" -w "$workdir"
      -v android-builder-gradle:/cache/gradle
      -v android-builder-cargo:/cache/cargo
      -v android-builder-android:/cache/android
      -e GRADLE_OPTS=-Dorg.gradle.vfs.watch=false)
[[ -t 0 && -t 1 ]] && args+=(-it)
[[ -n "$keystore" ]] && args+=(-v "$keystore:/cache/android/debug.keystore:ro")

# A local.properties from the host points sdk.dir at a host path; hide it.
while IFS= read -r file; do
    args+=(-v "/dev/null:/src/${file#"$root"/}:ro")
done < <(find "$root" -maxdepth 3 -name local.properties -not -path '*/third_party/*')

# shellcheck disable=SC2206
# The ${x[@]+...} form keeps an empty array working under set -u in bash 3.2 (macOS).
extra=(${BUILDER_DOCKER_ARGS:-})
# docker images, not docker image inspect: with the containerd store, inspect misses
# images for another platform, such as this amd64 image on an Apple Silicon Mac.
if [ -z "$(docker images -q "$image" 2>/dev/null)" ]; then
    echo "No image $image. Build it from builder/ in enclave-ml/attested-model-delivery:" >&2
    echo "  docker build --platform linux/amd64 -t $image builder" >&2
    exit 1
fi
exec docker run "${args[@]}" ${extra[@]+"${extra[@]}"} "$image" "$@"
