"""The packaged model the server delivers, as written by `python -m model_delivery package`."""

from dataclasses import dataclass
from pathlib import Path

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ec
from model_delivery import Manifest, digest
from model_delivery.package import CIPHERTEXT_FILE, CONTENT_KEY_FILE, MANIFEST_FILE


@dataclass(frozen=True)
class LoadedPackage:
    manifest: Manifest
    signed_manifest: bytes
    digest: bytes
    content_key: bytes
    ciphertext_path: Path


def load_signing_key(path: str | Path) -> ec.EllipticCurvePrivateKey:
    key = serialization.load_pem_private_key(Path(path).read_bytes(), password=None)
    if not isinstance(key, ec.EllipticCurvePrivateKey) or key.curve.name != "secp256r1":
        raise ValueError("signing key must be a P-256 private key")
    return key


def load_package(directory: str | Path, signing_key: ec.EllipticCurvePrivateKey) -> LoadedPackage:
    """Loads a package and checks that `signing_key` signed it."""
    base = Path(directory)
    signed = (base / MANIFEST_FILE).read_bytes()
    manifest = Manifest.verify(signing_key.public_key(), signed)
    ciphertext = base / CIPHERTEXT_FILE
    if ciphertext.stat().st_size != manifest.ciphertext_size:
        raise ValueError(f"{ciphertext} does not have the size the manifest gives")
    return LoadedPackage(manifest, signed, digest(signed), (base / CONTENT_KEY_FILE).read_bytes(), ciphertext)
