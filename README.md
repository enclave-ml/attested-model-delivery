# Attested model delivery

Runs an ML model on an Android phone inside a protected VM (pKVM). A server
releases the model's key only to a VM whose attestation it accepts, so neither
the app nor the phone's owner can read the model.

![The delivery server, the app and the protected VM](docs/images/overview.svg)

## Get started

**[Startup guide](docs/startup-guide.md)**: run the demo app on a phone, with the server on your computer.

<img src="docs/images/app-chat.png" width="300" alt="The demo app answering a prompt from inside the protected VM"> <img src="docs/images/app-delivery.png" width="300" alt="The app's log: the VM is attested, and the model downloaded and stored">


The demo on a Pixel: the VM attests, receives the model and answers a prompt.
After a restart, it loads its stored model without attesting again.

https://github.com/user-attachments/assets/22895f5c-3e64-4ef0-93a2-5a244794e79f


## What is here

| Path | What |
| --- | --- |
| [`protocol/`](protocol) | The delivery formats, in Rust and Python |
| [`server/`](server) | The owner's server: checks attestation and releases the model |
| [`vm/`](vm) | The payload that runs inside the protected VM |
| [`android/`](android) | `PrivateModel`, the Android library. It builds and ships `vm/` |
| [`demo/`](demo) | A chat app on the library |

## Docs

- [Using the library](docs/android-library.md), [tests](docs/testing.md)
- [How it works](docs/architecture.md), [protocol](docs/protocol.md), [security](docs/security.md)
- [Device setup](docs/device-setup.md), [building](docs/building.md), [approving builds](docs/policy.md)
- [Server API](docs/server-api.md), [app to VM messages](docs/vm-messages.md)

Apache-2.0
