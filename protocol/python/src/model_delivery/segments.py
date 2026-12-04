"""Model encryption: AES-256-GCM over fixed-size segments (STREAM construction)."""

import struct
from typing import BinaryIO, Iterator

from cryptography.hazmat.primitives.ciphers.aead import AESGCM

from .manifest import TAG_BYTES, Manifest

# The largest segment the payload accepts (vm/src/messages.rs).
DEFAULT_CHUNK_BYTES = 1024 * 1024


def nonce(index: int) -> bytes:
    """0x00000000 || u64be(index). Unique because every package has a fresh key."""
    return bytes(4) + struct.pack(">Q", index)


def aad(final: bool, model_sha256: bytes, model_size: int) -> bytes:
    """u8 final || model SHA-256 || u64be size."""
    return bytes([final]) + model_sha256 + struct.pack(">Q", model_size)


def encrypt(content_key: bytes, plaintext: BinaryIO, ciphertext: BinaryIO, size: int,
            model_sha256: bytes, chunk_bytes: int = DEFAULT_CHUNK_BYTES) -> None:
    """Encrypts `size` bytes from `plaintext` into `ciphertext`."""
    cipher = AESGCM(content_key)
    index = done = 0
    while done < size:
        chunk = plaintext.read(min(chunk_bytes, size - done))
        if not chunk:
            raise ValueError("plaintext is shorter than its size")
        done += len(chunk)
        ciphertext.write(cipher.encrypt(nonce(index), chunk, aad(done == size, model_sha256, size)))
        index += 1


def segments(ciphertext: bytes, manifest: Manifest) -> Iterator[bytes]:
    """Splits a whole ciphertext into its segments."""
    step = manifest.chunk_bytes + TAG_BYTES
    return (ciphertext[i:i + step] for i in range(0, len(ciphertext), step))


class Decryptor:
    """Decrypts segments in order and checks the result against the manifest."""

    def __init__(self, content_key: bytes, manifest: Manifest):
        self._cipher = AESGCM(content_key)
        self._manifest = manifest
        self.next_index = 0
        self.received = 0

    def decrypt(self, index: int, final: bool, segment: bytes) -> bytes:
        """Raises ValueError for a wrong index, length or final flag and
        cryptography's InvalidTag for a modified segment."""
        m = self._manifest
        if index != self.next_index or self.received >= m.size:
            raise ValueError(f"expected segment {self.next_index}, got {index}")
        plain_size = min(m.chunk_bytes, m.size - self.received)
        if final != (self.received + plain_size == m.size) or len(segment) != plain_size + TAG_BYTES:
            raise ValueError(f"segment {index} has the wrong length or final flag")
        plaintext = self._cipher.decrypt(nonce(index), segment, aad(final, m.sha256, m.size))
        self.received += len(plaintext)
        self.next_index += 1
        return plaintext

    def decrypt_all(self, ciphertext: bytes) -> bytes:
        """Decrypts a whole ciphertext. The caller must still check the plaintext hash."""
        parts = list(segments(ciphertext, self._manifest))
        return b"".join(self.decrypt(i, i == len(parts) - 1, part) for i, part in enumerate(parts))
