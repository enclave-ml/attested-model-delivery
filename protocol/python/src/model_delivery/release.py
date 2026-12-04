"""The key release: the content key sealed with HPKE to the TEE's key, signed by the owner."""

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ec
from pyhpke import AEADId, CipherSuite, KDFId, KEMId

from . import cose

RELEASE_TYPE = "application/pvm-key-release"
HPKE_INFO = b"pvm-key-release-v1"

# RFC 9180: DHKEM(P-256, HKDF-SHA256), HKDF-SHA256, AES-256-GCM.
HPKE = CipherSuite.new(KEMId.DHKEM_P256_HKDF_SHA256, KDFId.HKDF_SHA256, AEADId.AES256_GCM)


def generate_recipient_key() -> tuple[bytes, bytes]:
    """A fresh recipient key pair: (32-byte private scalar, 65-byte uncompressed public point)."""
    key = ec.generate_private_key(ec.SECP256R1())
    private = key.private_numbers().private_value.to_bytes(32, "big")
    public = key.public_key().public_bytes(serialization.Encoding.X962,
                                           serialization.PublicFormat.UncompressedPoint)
    return private, public


def seal(content_key: bytes, manifest_digest: bytes, recipient_public_key: bytes,
         signing_key: ec.EllipticCurvePrivateKey) -> bytes:
    """Seals `content_key` to the recipient and signs the release.

    Raises ValueError if the recipient key is not a P-256 point."""
    recipient = HPKE.kem.deserialize_public_key(recipient_public_key)
    enc, sender = HPKE.create_sender_context(recipient, info=HPKE_INFO)
    return cose.sign1(signing_key, RELEASE_TYPE, {
        "pvm_key": recipient_public_key,
        "enc": enc,
        "wrapped_key": sender.seal(content_key, aad=manifest_digest),
        "manifest_sha256": manifest_digest,
    })


def open_release(signed: bytes, owner_key: ec.EllipticCurvePublicKey, manifest_digest: bytes,
                 recipient_private_key: bytes, recipient_public_key: bytes) -> bytes:
    """Verifies a release for this recipient and manifest and returns the content key."""
    release = cose.verify1(owner_key, RELEASE_TYPE, signed)
    if release.get("pvm_key") != recipient_public_key:
        raise ValueError("key release is for another recipient key")
    if release.get("manifest_sha256") != manifest_digest:
        raise ValueError("key release is for another manifest")
    private = HPKE.kem.deserialize_private_key(recipient_private_key)
    recipient = HPKE.create_recipient_context(release["enc"], private, info=HPKE_INFO)
    return recipient.open(release["wrapped_key"], aad=manifest_digest)
