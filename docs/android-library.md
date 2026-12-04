# Using the pVM library in your app

`PrivateModel` runs a model inside a protected VM on the phone. It starts the
VM, gets the model from your delivery server, and streams answers.

You need a phone with protected VMs ([device setup](device-setup.md)), and a
delivery server that approves your app ([policy](policy.md)).

## Add it

In `settings.gradle.kts`:

```kotlin
include(":pvm")
project(":pvm").projectDir = file("path/to/attested-model-delivery/android")
```

In your app module:

```kotlin
android {
    defaultConfig { minSdk = 35; ndk { abiFilters += "arm64-v8a" } }
    ndkVersion = "27.2.12479018"
    packaging { jniLibs { useLegacyPackaging = true } }
    signingConfigs { getByName("debug") { enableV3Signing = true; enableV4Signing = true } }
}
dependencies { implementation(project(":pvm")) }
```

The VM needs its libraries stored uncompressed, and AVF needs both signatures.
Sign release builds the same way.

Put two files from `ca/generate.sh` in your app's assets:

- `owner.pub`, a copy of `model_signing.pub`. The VM uses it to check
  everything the server sends. Required.
- The CA of your server's certificate (`ca.crt`), if it is not publicly
  trusted. Any file name.

## Use it

```kotlin
val model = PrivateModel(context, PrivateModelConfig(
    serverUrl = "https://127.0.0.1:8443",
    serverCaAsset = "server_ca.crt",
))

lifecycleScope.launch {
    model.ensureLoaded()
    model.generate(prompt).collect { piece -> output.append(piece) }
}
```

`ensureLoaded()` starts the VM and loads the model. The first time it
downloads it from the server; after that the VM loads the copy it keeps, even
offline. `update()` gets a newer version. Apply your model's chat template to `prompt` before `generate()`.
Without `sampling`, the answer to a prompt is always the same; pass your
model's recommended `Sampling(temperature, topK, topP)` for more natural answers.

Before offering on-device chat, check
`PrivateModel.unavailableReason(context)`: it says why this phone cannot run
the model, or returns `null`.

## Reference

| Call | Does |
| --- | --- |
| `ensureLoaded()` | Starts the VM and loads the model. Needs the server only the first time |
| `update()` | Gets the server's newer model, if any |
| `generate(prompt, maxTokens, sampling)` | The answer, as a `Flow<String>` |
| `stop()` | Stops the VM. The model stays stored in it |
| `reset()` | Deletes the VM, its stored model and the download |
| `close()` | Stops the VM without waiting |
| `status` | A `StateFlow` for your UI: starting, downloading, attesting, delivering, ready, failed |

Calls run one at a time. Errors are thrown, and also shown in `status`.

| Setting | Default | Meaning |
| --- | --- | --- |
| `serverUrl` | | Delivery server |
| `serverCaAsset` | `null` | CA to pin; `null` trusts the system's CAs |
| `vmName` | `private-model` | Name of the VM, which keeps the model |
| `memoryBytes` | 4 GiB | VM memory. Must fit the model |
| `storageBytes` | 768 MiB | VM storage. Must fit the model |
| `debug` | `false` | Debuggable VM. Not private; the server rejects it by default |
| `log` | logcat | Where progress, and debug VM output, goes |

Changing `memoryBytes`, `storageBytes` or `debug` needs a `reset()`.

## Troubleshooting

| Message | Fix |
| --- | --- |
| `Missing android.permission.MANAGE_VIRTUAL_MACHINE` | `adb shell pm grant <package> android.permission.MANAGE_VIRTUAL_MACHINE` |
| `This device does not support protected VMs` | See [device setup](device-setup.md) |
| `Failed to create idsig` | Turn on `enableV3Signing` |
| `Missing the owner's public key` | Add `owner.pub` to the assets |
| `POST /attest returned HTTP 403` | The server rejected the VM, usually because the build is not approved. Start it with `DEBUG_ERRORS=1` to see why |
| `llama.cpp ABI mismatch` in the VM log | `vm/src/llama.rs` no longer matches the llama.cpp submodule |
