//! Model encryption: AES-256-GCM over fixed-size segments (STREAM construction).
//!
//! segment_i = AES-256-GCM(key, nonce = 0x00000000 || u64be(i),
//!                         aad = u8 final || model SHA-256 || u64be size)

use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{manifest::TAG_BYTES, Error, Manifest, Result};

pub fn nonce(index: u64) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[4..].copy_from_slice(&index.to_be_bytes());
    nonce
}

pub fn aad(final_segment: bool, model_sha256: &[u8], model_size: u64) -> Vec<u8> {
    [
        &[u8::from(final_segment)][..],
        model_sha256,
        &model_size.to_be_bytes(),
    ]
    .concat()
}

/// Encrypts a whole model. Returns the concatenated segments.
pub fn encrypt(content_key: &[u8; 32], model: &[u8], chunk_bytes: u32) -> Vec<u8> {
    let cipher = Aes256Gcm::new(content_key.into());
    let sha256 = Sha256::digest(model);
    let count = model.len().div_ceil(chunk_bytes as usize);
    let mut out = Vec::with_capacity(model.len() + count * TAG_BYTES as usize);
    for (index, chunk) in model.chunks(chunk_bytes as usize).enumerate() {
        let aad = aad(index + 1 == count, &sha256, model.len() as u64);
        let segment = cipher
            .encrypt(
                &Nonce::from(nonce(index as u64)),
                Payload {
                    msg: chunk,
                    aad: &aad,
                },
            )
            .expect("AES-GCM encryption of a bounded buffer cannot fail");
        out.extend_from_slice(&segment);
    }
    out
}

/// Decrypts segments in order and checks the result against the manifest.
pub struct Decryptor {
    cipher: Aes256Gcm,
    model_sha256: Vec<u8>,
    size: u64,
    chunk_bytes: u64,
    next_index: u64,
    received: u64,
    hash: Sha256,
}

impl Decryptor {
    pub fn new(content_key: &[u8], manifest: &Manifest) -> Result<Self> {
        Ok(Self {
            cipher: Aes256Gcm::new_from_slice(content_key)
                .map_err(|_| Error::Release("content key must be 32 bytes"))?,
            model_sha256: manifest.sha256.clone(),
            size: manifest.size,
            chunk_bytes: u64::from(manifest.chunk_bytes),
            next_index: 0,
            received: 0,
            hash: Sha256::new(),
        })
    }

    pub fn next_index(&self) -> u64 {
        self.next_index
    }

    /// The expected ciphertext length of segment `next_index`.
    pub fn next_len(&self) -> u64 {
        self.chunk_bytes
            .min(self.size.saturating_sub(self.received))
            + TAG_BYTES
    }

    /// Decrypts segment `index`. `UnexpectedIndex` and `WrongShape` leave the state
    /// unchanged; after `Authentication` the transfer should be abandoned.
    pub fn decrypt(
        &mut self,
        index: u64,
        final_segment: bool,
        segment: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>> {
        if index != self.next_index || self.received >= self.size {
            return Err(Error::UnexpectedIndex(self.next_index));
        }
        let plain_size = self.chunk_bytes.min(self.size - self.received);
        let expected_final = self.received + plain_size == self.size;
        if final_segment != expected_final || segment.len() as u64 != plain_size + TAG_BYTES {
            return Err(Error::WrongShape);
        }
        let aad = aad(final_segment, &self.model_sha256, self.size);
        let plaintext = Zeroizing::new(
            self.cipher
                .decrypt(
                    &Nonce::from(nonce(index)),
                    Payload {
                        msg: segment,
                        aad: &aad,
                    },
                )
                .map_err(|_| Error::Authentication)?,
        );
        self.hash.update(&*plaintext);
        self.received += plaintext.len() as u64;
        self.next_index += 1;
        Ok(plaintext)
    }

    /// True if the whole model was received and matches the manifest's hash.
    pub fn finish(self) -> bool {
        self.received == self.size && self.hash.finalize()[..] == self.model_sha256[..]
    }
}
