# Delivery server

Serves an encrypted model, and releases its key only to a VM whose attestation
passes your policy. Android evidence is checked with
[avf-attestation](https://github.com/enclave-ml/avf-attestation), a submodule
in `avf-attestation/`.

## Run

From the repository root:

1. Make test keys, and add Google's AVF root certificate:

   ```bash
   ./ca/generate.sh
   cp /path/to/google_root_ca.pem ca/out/
   ```

2. Approve your app build ([more](../docs/policy.md)):

   ```bash
   PYTHONPATH=server/avf-attestation python3 -m avf_attestation add-build server/config/policy.json app.apk --replace
   ```

3. Put the model in `models/` and start it, naming the model. The first start
   encrypts it into `model-package/`:

   ```bash
   MODEL_FILE=models/model.gguf MODEL_ID=my-model docker compose -f server/compose.yaml up --build
   ```

   To serve another model, delete `model-package/` and start again with a new
   `MODEL_VERSION` (default 1). The server will not start while
   `model-package/` holds a different model or version.

It listens on `127.0.0.1:8443`, which a phone on USB reaches with
`adb reverse tcp:8443 tcp:8443`. Set `SERVER_IP` to change the address. Set
`DEBUG_ERRORS=1` to see why a phone is rejected.

It serves one model at a time and keeps sessions in memory.

## Settings

The compose file sets these; change them only to run the server another way.

| Variable | Meaning |
| --- | --- |
| `DELIVERY_TLS_CERT`, `DELIVERY_TLS_KEY` | TLS certificate and key |
| `DELIVERY_SIGNING_KEY` | Owner key that signed the package |
| `DELIVERY_PACKAGE` | Folder made by `python -m model_delivery package` |
| `DELIVERY_AVF_ROOTS` | Trusted AVF root certificates, `:`-separated |
| `DELIVERY_POLICY` | Policy file |
| `DELIVERY_DEBUG_ERRORS` | `1` to name the failed check in 403 responses |
| `DELIVERY_SAVE_EVIDENCE` | Folder to keep each evidence received. Development only |
| `DELIVERY_HOST`, `DELIVERY_PORT` | Default `127.0.0.1:8443` |

## More

- [HTTP API](../docs/server-api.md), [approving builds](../docs/policy.md)
- [Test keys](../ca/README.md), [tests](../docs/testing.md)