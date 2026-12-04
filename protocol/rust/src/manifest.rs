//! The signed model manifest.

use p256::ecdsa::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{cose, Error, Result};

pub const MANIFEST_TYPE: &str = "application/pvm-manifest";
pub(crate) const TAG_BYTES: u64 = 16;
const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const MAX_CHUNK_BYTES: u32 = 16 * 1024 * 1024;

/// One encrypted model version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub model_id: String,
    pub version: u64,
    /// Plaintext bytes.
    pub size: u64,
    /// Plaintext bytes per segment.
    pub chunk_bytes: u32,
    /// SHA-256 of the plaintext.
    #[serde(with = "serde_bytes")]
    pub sha256: Vec<u8>,
    /// SHA-256 of the whole ciphertext.
    #[serde(with = "serde_bytes")]
    pub ciphertext_sha256: Vec<u8>,
}

/// A manifest whose owner signature was checked, with the digest releases are bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedManifest {
    pub manifest: Manifest,
    /// SHA-256 of the whole COSE_Sign1.
    pub digest: [u8; 32],
}

impl Manifest {
    pub fn chunk_count(&self) -> u64 {
        self.size.div_ceil(u64::from(self.chunk_bytes))
    }

    pub fn ciphertext_size(&self) -> u64 {
        self.size + self.chunk_count() * TAG_BYTES
    }

    /// Returns the manifest as a COSE_Sign1.
    pub fn sign(&self, key: &SigningKey) -> Vec<u8> {
        cose::sign(self, MANIFEST_TYPE, key)
    }

    /// Verifies a signed manifest and checks its fields.
    pub fn verify(signed: &[u8], key: &VerifyingKey) -> Result<VerifiedManifest> {
        let manifest: Manifest = cose::verify(signed, MANIFEST_TYPE, key)?;
        if manifest.sha256.len() != 32 || manifest.ciphertext_sha256.len() != 32 {
            return Err(Error::Manifest("hashes must be 32 bytes"));
        }
        if !(1..=MAX_MODEL_BYTES).contains(&manifest.size)
            || !(1..=MAX_CHUNK_BYTES).contains(&manifest.chunk_bytes)
        {
            return Err(Error::Manifest("size or chunk_bytes out of range"));
        }
        Ok(VerifiedManifest {
            manifest,
            digest: Sha256::digest(signed).into(),
        })
    }
}
