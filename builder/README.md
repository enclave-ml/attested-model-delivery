# Builder image

A Docker image with everything needed to build the Android library and apps:
JDK 25, Android SDK 35, NDK 27.2, CMake 3.22.1 and Rust 1.97.

```bash
cd demo && ../builder/build.sh ./gradlew :app:assembleDebug
```

`build.sh` works in any git repository, so you can copy it into your app's.
See [building](../docs/building.md).

The image contains the Android SDK, which is under Google's
[Android SDK license](https://developer.android.com/studio/terms).
