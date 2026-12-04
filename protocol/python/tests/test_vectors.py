"""Checks the shared test vectors, as every implementation must."""

import hashlib
import json
from pathlib import Path

import pytest
from cryptography.exceptions import InvalidSignature, InvalidTag
from cryptography.hazmat.primitives import serialization

from model_delivery import Decryptor, Manifest, digest, open_release
from model_delivery.segments import aad, nonce

V = json.loads((Path(__file__).parents[2] / "test-vectors" / "vectors.json").read_text())
h = bytes.fromhex
OWNER = serialization.load_pem_public_key(V["owner_public_key_pem"].encode())
BAD = V["invalid"]


def manifest() -> Manifest:
    return Manifest.verify(OWNER, h(V["manifest"]))


def open_with(release: bytes) -> bytes:
    return open_release(release, OWNER, h(V["manifest_sha256"]),
                        h(V["recipient_private_key"]), h(V["recipient_public_key"]))


def test_segment_nonce_and_aad_layout():
    m = manifest()
    for segment in V["segments"]:
        i = segment["index"]
        assert nonce(i) == h(segment["nonce"])
        assert aad(i == m.chunk_count - 1, m.sha256, m.size) == h(segment["aad"])


def test_full_path():
    m = manifest()
    assert digest(h(V["manifest"])) == h(V["manifest_sha256"])
    assert hashlib.sha256(h(V["ciphertext"])).digest() == m.ciphertext_sha256
    content_key = open_with(h(V["release"]))
    assert content_key == h(V["content_key"])
    plaintext = Decryptor(content_key, m).decrypt_all(h(V["ciphertext"]))
    assert plaintext == h(V["model"])
    assert hashlib.sha256(plaintext).digest() == m.sha256


def test_manifest_signed_by_other_owner():
    with pytest.raises(InvalidSignature):
        Manifest.verify(OWNER, h(BAD["manifest_signed_by_other_owner"]))


def test_manifest_signed_as_release():
    with pytest.raises(ValueError):
        Manifest.verify(OWNER, h(BAD["manifest_signed_as_release"]))
    with pytest.raises(ValueError):
        open_with(h(V["manifest"]))


@pytest.mark.parametrize("name", ["release_for_other_recipient", "release_for_other_manifest"])
def test_release_for_someone_else(name):
    with pytest.raises(ValueError):
        open_with(h(BAD[name]))


def test_tampered_ciphertext():
    with pytest.raises(InvalidTag):
        Decryptor(h(V["content_key"]), manifest()).decrypt_all(h(BAD["ciphertext_tampered"]))
