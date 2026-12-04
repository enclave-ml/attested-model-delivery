# Attested model delivery protocol

A model owner releases an encrypted model's key only to a trusted execution
environment (TEE) whose attestation evidence it accepts. An untrusted host
carries every message but never sees the key or the plaintext model.

This document defines the formats. Transport is described separately:
[server API](server-api.md) and [app to VM messages](vm-messages.md).

## Roles

| Role | Does | Trusted by the owner |
| --- | --- | --- |
| Owner | Packages models, verifies evidence, signs key releases | Yes |
| Host | Downloads the ciphertext, relays messages | No |
| TEE | Proves what it runs, opens the release, decrypts and uses the model | Only after attestation |

On Android with pKVM, the host is the app and the TEE is a protected VM running
the app's payload. The owner public key is in the app's assets, which the VM's
attestation covers.

## Flow

![The delivery protocol between owner, host and TEE](images/delivery-sequence.svg)

1. The owner publishes the signed manifest and the ciphertext. Both are public.
2. For each attestation the owner issues a single-use nonce `N` and forgets it
   once used or expired.
3. The TEE makes a fresh P-256 key pair and gets platform evidence over
   `C = SHA-256(N || e_pub)`. The evidence therefore covers `e_pub`.
4. The owner checks the evidence against its policy and that it attests `C`
   for this session's `N`. Only then does it seal the content key to `e_pub`.
5. The TEE accepts the release only if it is signed by the owner key built into
   the TEE image, names its own `e_pub`, and names the manifest it was given.
6. The TEE decrypts the segments in order and accepts the model only if its
   size and SHA-256 match the manifest.

## Evidence

Evidence is a JSON object tagged with its format:

```json
{"format": "avf-x509", "certificates": ["<base64 DER, leaf first>", "..."]}
```

| Format | Contents | Where `C` is |
| --- | --- | --- |
| `avf-x509` | Certificate chain from AVF `AVmPayload_requestAttestation` | Challenge field of the leaf's attestation extension (OID `1.3.6.1.4.1.11129.2.1.29.1`) |
| `cca-token` | Reserved for Arm CCA attestation tokens | Realm challenge |

A verifier rejects formats it does not support.

## Keys

| Key | Held by | Purpose |
| --- | --- | --- |
| Owner signing key, P-256 | Owner. The public half is built into the TEE image | Signs manifests and releases |
| Content key (CEK), 32 bytes | Owner. One per packaged model version | Encrypts the model |
| `e_priv`, `e_pub`, P-256 | TEE. One per attestation | HPKE recipient |
| `N`, 32 bytes | Owner. One per session | Freshness |

## Signed messages

Tagged COSE_Sign1 ([RFC 9052](https://www.rfc-editor.org/rfc/rfc9052)), ES256,
empty external AAD, payload a CBOR map. The protected header holds exactly
`{1: -7, 3: <content type>}`. The content type stops one kind of message being
accepted as the other.

### Manifest

Content type `application/pvm-manifest`.

| Key | Type | Meaning |
| --- | --- | --- |
| `model_id` | text | Model name |
| `version` | uint | Increases with every package of the model |
| `size` | uint | Plaintext bytes |
| `chunk_bytes` | uint | Plaintext bytes per segment |
| `sha256` | bytes(32) | SHA-256 of the plaintext |
| `ciphertext_sha256` | bytes(32) | SHA-256 of the whole ciphertext, for the host and caches |

The manifest digest is the SHA-256 of the whole COSE_Sign1.

### Key release

Content type `application/pvm-key-release`.

| Key | Type | Meaning |
| --- | --- | --- |
| `pvm_key` | bytes(65) | The TEE's `e_pub`, uncompressed |
| `enc` | bytes | HPKE encapsulated key |
| `wrapped_key` | bytes | The sealed CEK |
| `manifest_sha256` | bytes(32) | Manifest digest |

HPKE ([RFC 9180](https://www.rfc-editor.org/rfc/rfc9180)), base mode:
DHKEM(P-256, HKDF-SHA256), HKDF-SHA256, AES-256-GCM. Info
`pvm-key-release-v1`, AAD the manifest digest.

The `pvm` in these identifiers is historical. They are kept for compatibility
with the first prototype.

## Model encryption

The plaintext is split into segments of `chunk_bytes` (1 MiB by default, the most the payload accepts); the
last one may be shorter. Segment `i` is:

```text
AES-256-GCM(CEK, nonce = 0x00000000 || u64be(i),
                 aad   = u8 final || model SHA-256 || u64be size)
```

`final` is 1 for the last segment and 0 otherwise. The index in the nonce
stops reordering; the final flag and size in the AAD stop truncation and
extension. Every package has a fresh CEK, so nonces never repeat. The
ciphertext is the concatenation of the segments, each 16 bytes longer than
its plaintext.

## Test vectors

[`protocol/test-vectors/vectors.json`](../protocol/test-vectors/vectors.json) holds one complete
delivery and a set of messages that must be rejected. Every implementation
must pass both.

## Design choices

| Choice | Why |
| --- | --- |
| Bind `e_pub` through the challenge, not the attested key | The same scheme works for AVF and CCA |
| No expiry in the release | It is bound to an `e_pub` that exists for one attestation; the TEE has no trusted clock |
| Encrypt once per model version, not per device | The ciphertext can be served from a CDN. One leaked CEK exposes that version everywhere |
| Ciphertext before attestation | It is public, and a failed attestation does not cost a new download |
