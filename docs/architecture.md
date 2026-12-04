# How it works

Four parts, each in its own folder:

![The four parts and how they connect](images/architecture.svg)

1. The owner packages a model with `protocol/python`: an encrypted model and a signed
   manifest. The server serves both to anyone.
2. The app downloads them, starts the VM, and asks the server for a nonce.
3. The payload makes a fresh key, attests it together with the nonce, and
   the app forwards the evidence.
4. If the evidence passes the server's policy, the server seals the model's
   key to the VM's key. The app forwards the release and the encrypted model.
5. The payload checks everything with the owner's key, decrypts the model
   into its memory, keeps a copy in the VM's encrypted storage, and answers
   prompts. After a restart it loads that copy without the server.

The formats are in [protocol.md](protocol.md); what they protect against is
in [security.md](security.md).

## Payload (`vm/`, Rust)

| File | Does |
| --- | --- |
| `lib.rs` | `AVmPayload_main`, the entry point Microdroid calls |
| `server.rs` | Accepts the app's connections and answers requests in order. Reads the owner key from `assets/owner.pub` |
| `messages.rs` | The request and reply types, and their framing ([vm-messages.md](vm-messages.md)) |
| `delivery.rs` | Delivery state: attested, receiving, done. Verifies the manifest and release, decrypts segments |
| `storage.rs` | Stores the model in encrypted storage, and restores it after a restart, checking the manifest and hash |
| `engine.rs` | Loads the model in llama.cpp and generates text |
| `avf.rs` | Safe wrappers for AVF's `vm_payload.h`: attestation, storage path, APK path |
| `llama.rs` | Declarations for `llama.h`, and a check that the structs still match it |
| `log.rs` | `info!`, `warn!` and `error!` to logcat |

All cryptography comes from the `model-delivery` crate in `protocol/rust`. Any
failure during a delivery drops its keys and partial model; only a segment
with the wrong index can be retried.

`CMakeLists.txt` builds the crate with Cargo, llama.cpp from the submodule,
and a stub of `libvm_payload.so` to link against, into `libpayload.so`.

## Android library (`android/`, Kotlin)

| File | Does |
| --- | --- |
| `PrivateModel.kt` | The public API. Runs one operation at a time on a background thread and reports `status` |
| `PrivateModelConfig.kt` | Settings |
| `VmHost.kt` | Creates, starts, stops and deletes the VM, and waits until the payload answers |
| `PayloadClient.kt` | One vsock connection to the payload, one method per request |
| `DeliveryServer.kt` | HTTPS calls to the server, with an optional pinned CA |
| `ModelDownload.kt` | The downloaded ciphertext: resumable download, hash check, reading segments |
| `Manifest.kt` | Reads manifest fields; the payload, not the app, checks its signature |
| `Utf8Pieces.kt` | Joins generated text pieces that split a character |

The library never sees the model's key or weights. Its Gradle build also
builds the payload, so the AAR contains `libpayload.so`.

## Server (`server/`, Python)

| File | Does |
| --- | --- |
| `app.py` | The HTTP API: manifest, model, challenge, attest ([server-api.md](server-api.md)) |
| `verifiers.py` | One verifier per evidence format. `avf-x509` uses `avf-attestation` |
| `package.py` | Loads the packaged model and checks it against the signing key |
| `__main__.py` | Configuration from environment variables, and TLS |

A session's nonce is used once, whatever the outcome, and expires after 120 s.

## Model delivery protocol (`protocol/`)

The protocol's code, in Rust and Python, both named `model-delivery`. The
payload uses the Rust crate (`protocol/rust`) to verify and decrypt; its tests
also package models. The server uses the Python package (`protocol/python`) to
package models and release keys. Both pass the same test vectors in
`protocol/test-vectors`.

## Tools

| Tool | Does |
| --- | --- |
| `builder/build.sh` | Runs a build in the builder container ([building.md](building.md)) |
| `ca/generate.sh` | Test CA, server certificate and owner key |
| `tools/device-check.sh` | Checks a phone over adb ([device-setup.md](device-setup.md)) |
| `python -m avf_attestation add-build` | Approves an APK build in the server's policy ([policy.md](policy.md)) |
