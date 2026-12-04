"""COSE_Sign1 (RFC 9052) with ES256, as used for manifests and key releases."""

import cbor2
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.asymmetric.utils import (decode_dss_signature,
                                                              encode_dss_signature)

COSE_SIGN1_TAG = 18
ALG, CONTENT_TYPE = 1, 3  # protected header labels
ES256 = -7


def _to_be_signed(protected: bytes, payload: bytes) -> bytes:
    return cbor2.dumps(["Signature1", protected, b"", payload])


def sign1(key: ec.EllipticCurvePrivateKey, content_type: str, payload: dict) -> bytes:
    """Signs the CBOR encoding of `payload`. Returns a tagged COSE_Sign1."""
    protected = cbor2.dumps({ALG: ES256, CONTENT_TYPE: content_type})
    body = cbor2.dumps(payload)
    r, s = decode_dss_signature(key.sign(_to_be_signed(protected, body), ec.ECDSA(hashes.SHA256())))
    signature = r.to_bytes(32, "big") + s.to_bytes(32, "big")
    return cbor2.dumps(cbor2.CBORTag(COSE_SIGN1_TAG, [protected, {}, body, signature]))


def verify1(key: ec.EllipticCurvePublicKey, content_type: str, data: bytes) -> dict:
    """Verifies a COSE_Sign1 of `content_type` and returns its payload.

    Raises ValueError for a malformed message or wrong content type, and
    cryptography's InvalidSignature for a bad signature."""
    message = cbor2.loads(data)
    if not isinstance(message, cbor2.CBORTag) or message.tag != COSE_SIGN1_TAG:
        raise ValueError("not a tagged COSE_Sign1")
    if not isinstance(message.value, (list, tuple)) or len(message.value) != 4:
        raise ValueError("COSE_Sign1 must have four elements")
    protected, _, body, signature = message.value
    if cbor2.loads(protected) != {ALG: ES256, CONTENT_TYPE: content_type}:
        raise ValueError(f"not an ES256 {content_type}")
    if not isinstance(signature, bytes) or len(signature) != 64:
        raise ValueError("ES256 signature must be 64 bytes")
    der = encode_dss_signature(int.from_bytes(signature[:32], "big"),
                               int.from_bytes(signature[32:], "big"))
    key.verify(der, _to_be_signed(protected, body), ec.ECDSA(hashes.SHA256()))
    payload = cbor2.loads(body)
    if not isinstance(payload, dict):
        raise ValueError("COSE payload must be a CBOR map")
    return payload
