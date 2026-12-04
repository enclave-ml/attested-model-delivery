# Test vectors

`vectors.json` holds one complete delivery (owner key, manifest, release,
recipient key, ciphertext, plaintext) and, under `invalid`, messages that must
be rejected. The keys are for tests only.

Signatures and HPKE are randomized, so `generate.py` gives different bytes on
every run. Commit the new file only after both implementations pass it.
