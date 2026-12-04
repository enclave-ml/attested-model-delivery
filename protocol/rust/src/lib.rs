//! Reference implementation of the attested model delivery formats.
//! The formats are specified in `docs/protocol.md`.
//!
//! - [`Manifest`]: the owner-signed description of one encrypted model version.
//! - [`release`]: the content key sealed with HPKE to a TEE's key, signed by the owner.
//! - [`segments`]: AES-256-GCM segment encryption of the model.
//! - [`package`]: all three at once, as the owner does before serving a model.

pub mod cose;
mod error;
mod manifest;
pub mod release;
pub mod segments;

pub use error::{Error, Result};
pub use manifest::{Manifest, VerifiedManifest, MANIFEST_TYPE};
pub use release::{RecipientKey, HPKE_INFO, RELEASE_TYPE};
pub use segments::Decryptor;

use p256::ecdsa::SigningKey;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// A packaged model: the signed manifest and ciphertext are public, the content key is not.
pub struct Package {
    pub manifest: Manifest,
    pub signed_manifest: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub content_key: Zeroizing<[u8; 32]>,
}

/// Encrypts `model` under a fresh content key and signs its manifest.
pub fn package(
    model: &[u8],
    model_id: &str,
    version: u64,
    chunk_bytes: u32,
    owner: &SigningKey,
) -> Package {
    let mut content_key = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(content_key.as_mut());
    let ciphertext = segments::encrypt(&content_key, model, chunk_bytes);
    let manifest = Manifest {
        model_id: model_id.to_string(),
        version,
        size: model.len() as u64,
        chunk_bytes,
        sha256: Sha256::digest(model).to_vec(),
        ciphertext_sha256: Sha256::digest(&ciphertext).to_vec(),
    };
    let signed_manifest = manifest.sign(owner);
    Package {
        manifest,
        signed_manifest,
        ciphertext,
        content_key,
    }
}
