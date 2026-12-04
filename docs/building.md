# Building the Android apps

The apps build inside a Docker image, so you only need Docker and git. The
Gradle build is in `demo/`; it builds the library in `android/` with it.

## Build

Once, from the repository root:

```bash
git submodule update --init
docker build --platform linux/amd64 -t android-builder builder
./ca/generate.sh
```

Then, every time:

```bash
cd demo
../builder/build.sh ./gradlew :app:assembleDebug
```

The APK is in `demo/app/build/outputs/apk/debug/`. Install it with
`adb install`.

## Use your own signing key

The server approves a build by its code and by its signing key. Without a key,
the first build creates one and keeps reusing it. To sign with your own:

```bash
../builder/build.sh --keystore ~/.android/debug.keystore ./gradlew :app:assembleDebug
```

Use the same key and the same image for every build you approve. A different key or
a different toolchain gives a build the server does not know.

## Build options

Pass them to Gradle as `-Pname=value`:

| Option | Default | Meaning |
| --- | --- | --- |
| `serverUrl` | `https://127.0.0.1:8443` | Delivery server the app uses; the default works over USB |
| `ownerKeyFile` | `ca/out/model_signing.pub` | Copied into the APK as `assets/owner.pub` |
| `serverCaFile` | `ca/out/ca.crt` | CA the app pins for the server |
| `vmDebug` | `false` | Debuggable VM; the default policy rejects it |

## Apple Silicon Macs

The image is linux/amd64, because Google ships the Android tools for Linux only
on x86-64. In Docker Desktop, turn on "Use Rosetta for x86/amd64 emulation"
(Settings, General). Without it, building the image can fail with
`exit code: 133`, and builds are much slower.

## Behind a proxy

Pass Docker flags through `BUILDER_DOCKER_ARGS`:

```bash
BUILDER_DOCKER_ARGS="-e https_proxy=http://proxy:3128" ../builder/build.sh ./gradlew :app:assembleDebug
```

If the proxy inspects HTTPS, the image must also trust its CA.

## Without Docker

Install the versions below, plus the Android SDK packages
`platforms;android-35`, `build-tools;36.0.0`, `ndk;27.2.12479018` and
`cmake;3.22.1`, and the Rust target `aarch64-linux-android`. Then run
`./gradlew :app:assembleDebug` in `demo/`.

| Tool | Version | Why |
| --- | --- | --- |
| JDK | Temurin 25 | Runs Gradle 9.6 and AGP 9.4 |
| Android platform, build tools | 35, 36.0.0 | AVF remote attestation needs API 35; AGP 9.4 needs build tools 36 |
| NDK | 27.2.12479018 | The library's `ndkVersion` |
| CMake | 3.22.1 | The payload's `CMakeLists.txt` |
| Rust | 1.97.0 | The payload |

To change a tool in the image, edit its `ARG` in `builder/Dockerfile` and
build the image again. New builds then need approving again.

## Good to know

- `BUILDER_IMAGE` selects another image.
- The image only builds. Run the app on a phone with protected VMs.
- To delete the caches, including the generated signing key:

  ```bash
  docker volume rm android-builder-gradle android-builder-cargo android-builder-android
  ```
