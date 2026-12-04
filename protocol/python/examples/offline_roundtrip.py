"""The whole delivery path in one process, no device or server needed:

    python python/examples/offline_roundtrip.py

The owner packages a model, the TEE makes a recipient key, the owner seals the
content key to it, and the TEE opens it and decrypts the model."""

import hashlib
import tempfile
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric import ec

from model_delivery import Decryptor, Manifest, digest, generate_recipient_key, open_release, package_model, seal

with tempfile.TemporaryDirectory() as tmp:
    model = Path(tmp) / "model.gguf"
    model.write_bytes(b"weights of a very small model" * 10_000)

    # Owner, once per model version.
    owner = ec.generate_private_key(ec.SECP256R1())
    package = package_model(model, Path(tmp) / "package", "tiny", 1, owner)
    print(f"packaged {package.manifest.size} bytes into {package.manifest.chunk_count} segments")

    # TEE: a fresh key, which attestation evidence would bind to the server's nonce.
    private, public = generate_recipient_key()

    # Owner, after verifying the evidence.
    signed_manifest = (Path(tmp) / "package" / "manifest.cose").read_bytes()
    release = seal(package.content_key, digest(signed_manifest), public, owner)

    # TEE: verify the manifest, open the content key, decrypt what the host relays.
    manifest = Manifest.verify(owner.public_key(), signed_manifest)
    content_key = open_release(release, owner.public_key(), digest(signed_manifest), private, public)
    ciphertext = (Path(tmp) / "package" / "model.enc").read_bytes()
    plaintext = Decryptor(content_key, manifest).decrypt_all(ciphertext)
    assert hashlib.sha256(plaintext).digest() == manifest.sha256
    print(f"decrypted and verified {len(plaintext)} bytes")
