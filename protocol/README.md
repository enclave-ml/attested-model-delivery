# Model delivery protocol

The code that implements the [model delivery protocol](../docs/protocol.md):
encrypting a model, signing its manifest, and releasing its key only to an
attested TEE.

| Path | What | Used by |
| --- | --- | --- |
| [`rust/`](rust) | Checks the manifest, opens the key release and decrypts the model. Also packages models, for its tests | `vm/` |
| [`python/`](python) | Packages a model and releases its key | `server/` |
| [`test-vectors/`](test-vectors) | One full delivery, and inputs that must be rejected | Both |

Both are named `model-delivery`, so the code imports `model_delivery`.

No device or server needed to try them:

```bash
cd protocol/rust && cargo run --example roundtrip
```

```bash
pip install ./protocol/python && python protocol/python/examples/offline_roundtrip.py
```

Package a model for the server:

```bash
python -m model_delivery package models/model.gguf model-package/ --model-id qwen3-0.6b --version 1 --signing-key ca/out/model_signing.key
```

Both implementations run the shared test vectors in their tests. To
regenerate them: `python protocol/test-vectors/generate.py`.
