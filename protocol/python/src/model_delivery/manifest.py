"""The signed model manifest."""

import hashlib
from dataclasses import asdict, dataclass

from cryptography.hazmat.primitives.asymmetric import ec

from . import cose

MANIFEST_TYPE = "application/pvm-manifest"
TAG_BYTES = 16


@dataclass(frozen=True)
class Manifest:
    """One encrypted model version."""
    model_id: str
    version: int
    size: int               # plaintext bytes
    chunk_bytes: int        # plaintext bytes per segment
    sha256: bytes           # of the plaintext
    ciphertext_sha256: bytes

    @property
    def chunk_count(self) -> int:
        return -(-self.size // self.chunk_bytes)

    @property
    def ciphertext_size(self) -> int:
        return self.size + self.chunk_count * TAG_BYTES

    def sign(self, key: ec.EllipticCurvePrivateKey) -> bytes:
        """Returns the manifest as a COSE_Sign1."""
        return cose.sign1(key, MANIFEST_TYPE, asdict(self))

    @classmethod
    def verify(cls, key: ec.EllipticCurvePublicKey, signed: bytes) -> "Manifest":
        """Verifies a signed manifest and checks its fields."""
        fields = cose.verify1(key, MANIFEST_TYPE, signed)
        try:
            manifest = cls(**fields)
        except TypeError as error:
            raise ValueError(f"manifest has unexpected fields: {error}") from error
        if (len(manifest.sha256) != 32 or len(manifest.ciphertext_sha256) != 32
                or manifest.size < 1 or manifest.chunk_bytes < 1):
            raise ValueError("manifest fields are out of range")
        return manifest


def digest(signed_manifest: bytes) -> bytes:
    """SHA-256 of the whole COSE_Sign1. Key releases are bound to it."""
    return hashlib.sha256(signed_manifest).digest()
