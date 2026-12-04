# VM payload

Rust code that runs inside the protected VM: attestation, delivery and
llama.cpp. The [Android library](../android) builds it and ships it in the app.

- [How it works](../docs/architecture.md)
- [Messages between the app and the VM](../docs/vm-messages.md)

After updating the llama.cpp submodule, check that the structs in
`src/llama.rs` still match `llama.h`. The payload refuses to load a model if
their sizes differ.
