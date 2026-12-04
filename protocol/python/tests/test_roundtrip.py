"""Round trips: package, seal, open and decrypt, and the ways each step rejects bad input."""

import hashlib

import pytest
from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ec

from model_delivery import Decryptor, Manifest, digest, generate_recipient_key, open_release, package_model, seal
from model_delivery.package import already_packaged
from model_delivery.segments import segments


@pytest.fixture
def owner():
    return ec.generate_private_key(ec.SECP256R1())


@pytest.fixture
def package(tmp_path, owner):
    model = tmp_path / "model.bin"
    model.write_bytes(bytes(range(256)) * 600)  # 153600 bytes: two full 64 KiB segments and a partial one
    return package_model(model, tmp_path / "out", "test", 3, owner, chunk_bytes=64 * 1024), tmp_path


def test_package_round_trip(package, owner):
    result, tmp = package
    ciphertext = (tmp / "out" / "model.enc").read_bytes()
    signed = (tmp / "out" / "manifest.cose").read_bytes()
    manifest = Manifest.verify(owner.public_key(), signed)
    assert manifest == result.manifest
    assert len(ciphertext) == manifest.ciphertext_size
    assert hashlib.sha256(ciphertext).digest() == manifest.ciphertext_sha256

    private, public = generate_recipient_key()
    release = seal(result.content_key, digest(signed), public, owner)
    content_key = open_release(release, owner.public_key(), digest(signed), private, public)
    plaintext = Decryptor(content_key, manifest).decrypt_all(ciphertext)
    assert plaintext == (tmp / "model.bin").read_bytes()


def test_reordered_and_truncated_segments_fail(package):
    result, tmp = package
    parts = list(segments((tmp / "out" / "model.enc").read_bytes(), result.manifest))
    with pytest.raises(InvalidTag):
        Decryptor(result.content_key, result.manifest).decrypt(0, False, parts[1])
    decryptor = Decryptor(result.content_key, result.manifest)
    decryptor.decrypt(0, False, parts[0])
    with pytest.raises(ValueError):  # segment 1 is not final
        decryptor.decrypt(1, True, parts[1])


def test_content_key_file_is_private(package):
    _, tmp = package
    assert (tmp / "out" / "content.key").stat().st_mode & 0o777 == 0o600


def test_public_key_is_not_accepted_as_owner(owner):
    other = ec.generate_private_key(ec.SECP256R1()).public_key()
    signed = Manifest("m", 1, 1, 1, bytes(32), bytes(32)).sign(owner)
    with pytest.raises(Exception):
        Manifest.verify(other, signed)


def test_already_packaged(package, owner):
    _, tmp = package
    model, out, key = tmp / "model.bin", tmp / "out", owner.public_key()
    assert already_packaged(model, out, "test", 3, key)
    assert not already_packaged(model, tmp / "empty", "test", 3, key)
    with pytest.raises(ValueError, match="test version 3"):
        already_packaged(model, out, "test", 4, key)
    other = tmp / "other.bin"
    other.write_bytes(b"another model")
    with pytest.raises(ValueError, match="another file"):
        already_packaged(other, out, "test", 3, key)
