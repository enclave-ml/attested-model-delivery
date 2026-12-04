# HTTP API

HTTPS, JSON bodies, binary fields in base64. Formats are defined in
[protocol.md](protocol.md).

| Endpoint | Request | Response |
| --- | --- | --- |
| `GET /manifest` | | Signed manifest, `application/cose` |
| `GET /model` | Optional `Range: bytes=<offset>-` | Ciphertext |
| `POST /challenge` | `model_id`, `version` | `session_id`, `nonce`, `expires_at` |
| `POST /attest` | `session_id`, `evidence`, `ephemeral_public_key` | `verified`, `release` |
| `GET /health` | | `{"status": "ok"}` |

`evidence` is `{"format": "avf-x509", "certificates": [...]}`, leaf first.
The TEE must attest `SHA-256(nonce || ephemeral_public_key)`.

## Errors

| Status | When |
| --- | --- |
| `400` | Unknown evidence format, or a malformed key |
| `403` | Unknown, expired or used session; evidence rejected |
| `404` | `/challenge` for a model or version not served |
| `503` | Too many open sessions |

A session lasts 120 s and is consumed by the first `/attest`, whatever the
outcome. `403` says only `attestation failed` unless `DELIVERY_DEBUG_ERRORS=1`.
