# Security properties and limits

## What the formats guarantee

| Property | How |
| --- | --- |
| The CEK reaches only the attested TEE | Sealed with HPKE to `e_pub`, which the evidence covers through `C` |
| Evidence cannot be replayed | `N` is single use; `C` binds it to `e_pub` |
| A release cannot be redirected | It names `e_pub` and the manifest digest, and the CEK is sealed with the digest as AAD |
| The model cannot be modified or swapped | Owner-signed manifest, per-segment AEAD, plaintext hash |
| A manifest is never taken for a release | Different COSE content types |

All of this assumes the owner key is safe, the TEE image embeds the right
owner public key, and the platform's attestation is sound.

## What they do not cover

- **Policy.** Which evidence is acceptable is the verifier's decision. See the
  verifier for the platform, for example `avf-attestation`.
- **One CEK per model version.** If one TEE is compromised, that version of the
  model is exposed on every device.
- **Restarts without the server.** An old release cannot be replayed: it only
  opens with the key the TEE made for that attestation. But after the first
  delivery, the pVM payload loads its stored model at start without asking the
  owner. It checks the owner's signature and the model's hash, so the host
  cannot make it load a model the owner did not sign. It cannot tell which
  version is current, though: the host can put back an older copy the owner
  signed.
- **Revocation.** The owner can stop a model, a version or an app build only
  for new deliveries, by no longer releasing it. A phone that already has the
  model keeps using it. Checking with the owner at every start would fix this
  and the rollback above, at the cost of needing the server each time; it is a
  TODO.
- **Model use.** The TEE answers whatever the host asks. Querying a model
  enough can reveal its behaviour without its weights.
- **Storage after delivery.** The pVM payload keeps the model in the VM's
  encrypted storage. The host cannot read it, but can change it, because the
  storage has no integrity protection. So the payload checks the model's hash
  just before loading it, and llama.cpp reads it all into VM memory at once.
  A host that changes the file between the check and the read can make the VM
  run a damaged model, but cannot choose what it runs, since it never sees
  plaintext. Microdroid does not let the payload write a sealed in-memory
  file, which would close this gap.
