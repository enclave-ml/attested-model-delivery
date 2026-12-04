"""Writes vectors.json. Run from the repository root:

    python test-vectors/generate.py

Signatures and HPKE encapsulation are randomized, so every run gives different
bytes. Both implementations must accept any output of this script."""

import hashlib
import io
import json
from pathlib import Path

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ec

from model_delivery import Manifest, digest, encrypt, generate_recipient_key, seal
from model_delivery.cose import sign1
from model_delivery.release import RELEASE_TYPE
from model_delivery.segments import aad, nonce

CHUNK_BYTES = 64


def pem(key) -> str:
    return key.public_key().public_bytes(
        serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo).decode()


def main() -> None:
    owner = ec.generate_private_key(ec.SECP256R1())
    other_owner = ec.generate_private_key(ec.SECP256R1())
    model = bytes(range(150))  # three segments: 64 + 64 + 22 bytes
    model_sha256 = hashlib.sha256(model).digest()
    content_key = bytes(range(32))

    out = io.BytesIO()
    encrypt(content_key, io.BytesIO(model), out, len(model), model_sha256, CHUNK_BYTES)
    ciphertext = out.getvalue()
    manifest = Manifest("vector-model", 7, len(model), CHUNK_BYTES, model_sha256,
                        hashlib.sha256(ciphertext).digest())
    signed_manifest = manifest.sign(owner)
    manifest_digest = digest(signed_manifest)

    recipient_private, recipient_public = generate_recipient_key()
    _, other_recipient = generate_recipient_key()
    release = seal(content_key, manifest_digest, recipient_public, owner)

    tampered = bytearray(ciphertext)
    tampered[CHUNK_BYTES + 16 + 3] ^= 1  # inside segment 1

    vectors = {
        "description": "Test-only keys. See docs/protocol.md.",
        "owner_public_key_pem": pem(owner),
        "model": model.hex(),
        "content_key": content_key.hex(),
        "manifest": signed_manifest.hex(),
        "manifest_sha256": manifest_digest.hex(),
        "ciphertext": ciphertext.hex(),
        "recipient_private_key": recipient_private.hex(),
        "recipient_public_key": recipient_public.hex(),
        "release": release.hex(),
        "segments": [
            {"index": i, "nonce": nonce(i).hex(), "aad": aad(i == 2, model_sha256, len(model)).hex()}
            for i in range(3)
        ],
        "invalid": {
            "manifest_signed_by_other_owner": manifest.sign(other_owner).hex(),
            "release_for_other_recipient":
                seal(content_key, manifest_digest, other_recipient, owner).hex(),
            "release_for_other_manifest":
                seal(content_key, hashlib.sha256(b"other").digest(), recipient_public, owner).hex(),
            "manifest_signed_as_release":
                sign1(owner, RELEASE_TYPE, {**manifest.__dict__}).hex(),
            "ciphertext_tampered": bytes(tampered).hex(),
        },
    }
    path = Path(__file__).with_name("vectors.json")
    path.write_text(json.dumps(vectors, indent=2) + "\n")
    print(f"Wrote {path}")


if __name__ == "__main__":
    main()
