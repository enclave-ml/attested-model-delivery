"""Packages a model: encrypt it under a fresh content key and sign its manifest."""

import hashlib
import secrets
from dataclasses import dataclass
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric import ec

from .manifest import Manifest
from .segments import DEFAULT_CHUNK_BYTES, encrypt

MANIFEST_FILE = "manifest.cose"
CIPHERTEXT_FILE = "model.enc"
CONTENT_KEY_FILE = "content.key"


@dataclass(frozen=True)
class Package:
    manifest: Manifest
    signed_manifest: bytes
    content_key: bytes


def _sha256_file(path: Path) -> bytes:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for block in iter(lambda: file.read(1024 * 1024), b""):
            digest.update(block)
    return digest.digest()


def package_model(model_path: str | Path, out_dir: str | Path, model_id: str, version: int,
                  signing_key: ec.EllipticCurvePrivateKey,
                  chunk_bytes: int = DEFAULT_CHUNK_BYTES) -> Package:
    """Writes model.enc, content.key and manifest.cose to `out_dir`.

    The manifest is written last, so its presence marks a complete package.
    content.key is secret; the other two files are public."""
    model, out = Path(model_path), Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    size = model.stat().st_size
    model_sha256 = _sha256_file(model)
    content_key = secrets.token_bytes(32)
    with model.open("rb") as plaintext, (out / CIPHERTEXT_FILE).open("wb") as ciphertext:
        encrypt(content_key, plaintext, ciphertext, size, model_sha256, chunk_bytes)

    manifest = Manifest(model_id, version, size, chunk_bytes, model_sha256,
                        _sha256_file(out / CIPHERTEXT_FILE))
    signed = manifest.sign(signing_key)
    key_file = out / CONTENT_KEY_FILE
    key_file.write_bytes(content_key)
    key_file.chmod(0o600)
    (out / MANIFEST_FILE).write_bytes(signed)
    return Package(manifest, signed, content_key)


def already_packaged(model_path: str | Path, out_dir: str | Path, model_id: str, version: int,
                     owner_key: ec.EllipticCurvePublicKey) -> bool:
    """True if `out_dir` already holds this model as `model_id` version `version`.

    Raises ValueError if it holds another package, so that one is not served by mistake."""
    signed = Path(out_dir) / MANIFEST_FILE
    if not signed.exists():
        return False
    m = Manifest.verify(owner_key, signed.read_bytes())
    if (m.model_id, m.version) != (model_id, version):
        raise ValueError(f"The existing package is {m.model_id} version {m.version}. "
                         f"Delete the package folder to package {model_id} version {version}.")
    if m.sha256 != _sha256_file(Path(model_path)):
        raise ValueError(f"The existing package holds another file as {m.model_id} version "
                         f"{m.version}. Delete the package folder and give the new file a new version.")
    return True
