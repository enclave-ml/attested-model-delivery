//! The TEE side of a model delivery: attest, then provision, then the encrypted segments.
//!
//! `provision` and `chunk` return the next segment index the payload expects. Sending
//! `provision` again with the same release resumes an interrupted transfer. Any other
//! failure drops back to `Idle`, which discards the keys and the partial model.
//!
//! A delivery is needed only the first time, or for a new version: after a restart, the
//! payload restores the stored model without the server (storage::restore).

use std::{mem, path::Path};

use model_delivery::{release, Decryptor, Error, Manifest, RecipientKey};
use p256::ecdsa::VerifyingKey;
use sha2::{Digest, Sha256};

use crate::messages::MAX_SEGMENT_BYTES;
use crate::storage::{self, ModelFile, VerifiedModel, MAX_MANIFEST_BYTES};

#[derive(Default)]
pub enum Delivery {
    #[default]
    Idle,
    /// Evidence sent; waiting for the key release.
    Attested(RecipientKey),
    /// Content key opened; receiving segments.
    Receiving(Box<Receiving>),
}

pub struct Receiving {
    /// SHA-256 of the accepted release, to recognise a resume.
    release_digest: [u8; 32],
    decryptor: Decryptor,
    file: ModelFile,
    signed_manifest: Vec<u8>,
}

/// C = SHA-256(N || e_pub): the challenge the platform attests.
pub fn bound_challenge(nonce: &[u8], public_key: &[u8]) -> [u8; 32] {
    Sha256::new()
        .chain_update(nonce)
        .chain_update(public_key)
        .finalize()
        .into()
}

impl Delivery {
    /// Starts a new delivery with a fresh key pair. Returns e_pub.
    pub fn begin(&mut self) -> Vec<u8> {
        let key = RecipientKey::generate();
        let public_key = key.public_key().to_vec();
        *self = Self::Attested(key);
        public_key
    }

    /// Verifies the manifest and release and opens the content key. If `directory` holds this
    /// exact model, loads it and returns the segment count with the model: nothing to send.
    /// Otherwise prepares to receive it and returns the next segment index: 0, or where to
    /// resume.
    pub fn provision(
        &mut self,
        signed_manifest: &[u8],
        signed_release: &[u8],
        owner: &VerifyingKey,
        directory: &Path,
    ) -> Result<(u64, Option<VerifiedModel>), String> {
        let release_digest: [u8; 32] = Sha256::digest(signed_release).into();
        if let Self::Receiving(receiving) = self {
            if receiving.release_digest == release_digest {
                return Ok((receiving.decryptor.next_index(), None));
            }
        }
        // One attempt per attestation: the key is dropped whatever happens next.
        let Self::Attested(key) = mem::take(self) else {
            return Err("no attestation is pending".to_string());
        };
        if signed_manifest.len() > MAX_MANIFEST_BYTES {
            return Err("the manifest is too large".to_string());
        }
        let manifest = Manifest::verify(signed_manifest, owner).map_err(|e| e.to_string())?;
        let content_key =
            release::open(signed_release, owner, &manifest, &key).map_err(|e| e.to_string())?;
        let decryptor =
            Decryptor::new(&content_key, &manifest.manifest).map_err(|e| e.to_string())?;
        let m = &manifest.manifest;
        if m.chunk_bytes > MAX_SEGMENT_BYTES {
            return Err(format!(
                "segments of {} bytes are larger than the {MAX_SEGMENT_BYTES} the payload accepts",
                m.chunk_bytes
            ));
        }

        match storage::load(directory, signed_manifest, m) {
            Ok(Some(model)) => {
                info!("Loaded the stored {} version {}", m.model_id, m.version);
                return Ok((m.chunk_count(), Some(model)));
            }
            Ok(None) => {}
            // A damaged copy is replaced by this delivery.
            Err(error) => warn!("{error}; receiving the model again"),
        }
        // Any stored model is another version: free its space for this one.
        storage::remove(directory)?;
        let file = ModelFile::create(directory, m)?;
        info!(
            "Release accepted: {} version {}, {} bytes in {} segments",
            m.model_id,
            m.version,
            m.size,
            m.chunk_count()
        );

        *self = Self::Receiving(Box::new(Receiving {
            release_digest,
            decryptor,
            file,
            signed_manifest: signed_manifest.to_vec(),
        }));
        Ok((0, None))
    }

    /// Decrypts and stores one segment. After the last one, returns the verified model.
    pub fn chunk(
        &mut self,
        index: u64,
        final_chunk: bool,
        ciphertext: &[u8],
    ) -> Result<(u64, Option<VerifiedModel>), String> {
        let Self::Receiving(receiving) = self else {
            return Err("no model is being provisioned".to_string());
        };
        let plaintext = match receiving.decryptor.decrypt(index, final_chunk, ciphertext) {
            Ok(plaintext) => plaintext,
            // The host sent the wrong segment; it may retry with the right one.
            Err(error @ (Error::UnexpectedIndex(_) | Error::WrongShape)) => {
                return Err(error.to_string())
            }
            Err(error) => return Err(self.abort(error.to_string())),
        };
        if let Err(error) = receiving.file.write(&plaintext) {
            return Err(self.abort(format!("cannot write segment {index}: {error}")));
        }
        if !final_chunk {
            return Ok((index + 1, None));
        }

        let Self::Receiving(receiving) = mem::take(self) else {
            unreachable!()
        };
        if !receiving.decryptor.finish() {
            return Err("the model does not match the manifest".to_string());
        }
        let model = receiving.file.commit(&receiving.signed_manifest)?;
        info!("Model decrypted, verified and stored");
        Ok((index + 1, Some(model)))
    }

    fn abort(&mut self, message: String) -> String {
        error!("{message}; delivery aborted");
        *self = Self::Idle;
        message
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use model_delivery::{package, Package};
    use p256::ecdsa::SigningKey;
    use rand_core::OsRng;

    use super::*;

    const SEGMENT: u32 = 40;

    /// A fresh directory, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let name = format!(
                "pvm-payload-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The model owner: a signing key and one packaged model.
    struct Owner {
        key: SigningKey,
        package: Package,
    }

    impl Owner {
        fn new(version: u64) -> Self {
            let key = SigningKey::random(&mut OsRng);
            let package = package(&model(), "tiny", version, SEGMENT, &key);
            Self { key, package }
        }

        /// The same owner's next version of the model.
        fn next_version(&self) -> Self {
            let version = self.package.manifest.version + 1;
            let package = package(&model(), "tiny", version, SEGMENT, &self.key);
            Self {
                key: self.key.clone(),
                package,
            }
        }

        /// Attests a fresh key and provisions this owner's current model.
        fn provision(&self, directory: &TempDir) -> (Delivery, u64, Option<VerifiedModel>) {
            let mut delivery = Delivery::Idle;
            let release = self.release(&delivery.begin());
            let (next, model) = delivery
                .provision(
                    &self.package.signed_manifest,
                    &release,
                    &self.public_key(),
                    &directory.0,
                )
                .unwrap();
            (delivery, next, model)
        }

        fn public_key(&self) -> VerifyingKey {
            *self.key.verifying_key()
        }

        fn release(&self, recipient: &[u8]) -> Vec<u8> {
            let digest = Sha256::digest(&self.package.signed_manifest).into();
            release::seal(&*self.package.content_key, &digest, recipient, &self.key).unwrap()
        }

        fn segments(&self) -> Vec<&[u8]> {
            self.package
                .ciphertext
                .chunks(SEGMENT as usize + 16)
                .collect()
        }
    }

    fn model() -> Vec<u8> {
        (0..100u8).collect()
    }

    /// A delivery that is receiving segments, its owner and its storage directory.
    fn receiving() -> (Delivery, Owner, TempDir) {
        let owner = Owner::new(3);
        let directory = TempDir::new();
        let (delivery, next, model) = owner.provision(&directory);
        assert_eq!(next, 0);
        assert!(model.is_none());
        (delivery, owner, directory)
    }

    /// Sends every segment and returns the loaded model.
    fn send_all(delivery: &mut Delivery, owner: &Owner) -> VerifiedModel {
        let segments = owner.segments();
        let mut loaded = None;
        for (index, segment) in segments.iter().enumerate() {
            let (next, model) = delivery
                .chunk(index as u64, index + 1 == segments.len(), segment)
                .unwrap();
            assert_eq!(next, index as u64 + 1);
            loaded = model;
        }
        loaded.unwrap()
    }

    #[test]
    fn bound_challenge_is_sha256_of_nonce_and_key() {
        let expected: [u8; 32] = Sha256::digest([&[1u8; 32][..], &[4u8; 65]].concat()).into();
        assert_eq!(bound_challenge(&[1; 32], &[4; 65]), expected);
    }

    #[test]
    fn restores_the_stored_model_offline() {
        let (mut delivery, owner, directory) = receiving();
        send_all(&mut delivery, &owner);

        let (stored, manifest) = storage::restore(&directory.0, &owner.public_key())
            .unwrap()
            .unwrap();
        assert_eq!(stored.bytes(), model());
        assert_eq!((manifest.model_id.as_str(), manifest.version), ("tiny", 3));
    }

    #[test]
    fn restore_finds_nothing_in_empty_storage() {
        let directory = TempDir::new();
        let owner = Owner::new(3);
        assert!(storage::restore(&directory.0, &owner.public_key())
            .unwrap()
            .is_none());
    }

    #[test]
    fn restore_rejects_a_changed_model_or_another_owner() {
        let (mut delivery, owner, directory) = receiving();
        send_all(&mut delivery, &owner);
        let stranger = Owner::new(3);
        assert!(storage::restore(&directory.0, &stranger.public_key())
            .unwrap_err()
            .contains("not valid"));

        std::fs::write(directory.0.join("model.gguf"), b"changed").unwrap();
        assert!(storage::restore(&directory.0, &owner.public_key())
            .unwrap_err()
            .contains("does not match"));
    }

    #[test]
    fn loads_the_stored_model_when_the_release_names_it() {
        let (mut delivery, owner, directory) = receiving();
        send_all(&mut delivery, &owner);

        let (delivery, next, loaded) = owner.provision(&directory);
        assert_eq!(next, owner.segments().len() as u64);
        assert_eq!(loaded.unwrap().bytes(), model());
        assert!(matches!(delivery, Delivery::Idle));
    }

    #[test]
    fn rejects_storage_changed_during_delivery() {
        // The host changes the stored bytes after the payload wrote them.
        let (mut delivery, owner, directory) = receiving();
        let segments = owner.segments();
        let last = segments.len() - 1;
        for (index, segment) in segments[..last].iter().enumerate() {
            delivery.chunk(index as u64, false, segment).unwrap();
        }
        std::fs::write(directory.0.join("model.gguf.tmp"), b"changed").unwrap();

        let result = delivery.chunk(last as u64, true, segments[last]);
        assert!(result.unwrap_err().contains("does not match"));
    }

    #[test]
    fn does_not_load_another_version() {
        // The host keeps or puts back version 3, but the server now releases version 4.
        let (mut delivery, owner, directory) = receiving();
        send_all(&mut delivery, &owner);
        let newer = owner.next_version();

        let (mut delivery, next, model) = newer.provision(&directory);
        assert_eq!(next, 0);
        assert!(model.is_none());
        assert!(
            !directory.0.join("model.gguf").exists(),
            "the old version is deleted"
        );
        send_all(&mut delivery, &newer);

        // And version 3 is not loaded once version 4 is stored.
        let (_, next, model) = owner.provision(&directory);
        assert_eq!((next, model.is_none()), (0, true));
    }

    #[test]
    fn receives_a_damaged_stored_model_again() {
        let (mut delivery, owner, directory) = receiving();
        send_all(&mut delivery, &owner);
        std::fs::write(directory.0.join("model.gguf"), b"changed").unwrap();

        let (mut delivery, next, loaded) = owner.provision(&directory);
        assert_eq!((next, loaded.is_none()), (0, true));
        assert_eq!(send_all(&mut delivery, &owner).bytes(), model());
    }

    #[test]
    fn resumes_the_same_release_only() {
        let owner = Owner::new(3);
        let mut delivery = Delivery::Idle;
        let release = owner.release(&delivery.begin());
        let manifest = &owner.package.signed_manifest;
        let directory = TempDir::new();
        delivery
            .provision(manifest, &release, &owner.public_key(), &directory.0)
            .unwrap();
        delivery.chunk(0, false, owner.segments()[0]).unwrap();

        let (next, model) = delivery
            .provision(manifest, &release, &owner.public_key(), &directory.0)
            .unwrap();
        assert_eq!((next, model.is_none()), (1, true));
        let mut other = release.clone();
        other[10] ^= 1;
        assert!(delivery
            .provision(manifest, &other, &owner.public_key(), &directory.0)
            .is_err());
    }

    #[test]
    fn wrong_index_or_flag_can_be_retried() {
        let (mut delivery, owner, _directory) = receiving();
        let segments = owner.segments();
        assert!(delivery
            .chunk(1, false, segments[1])
            .unwrap_err()
            .contains("expected segment 0"));
        assert!(delivery.chunk(0, true, segments[0]).is_err());
        assert!(delivery.chunk(0, false, segments[0]).is_ok());
    }

    #[test]
    fn swapped_segment_aborts() {
        let (mut delivery, owner, _directory) = receiving();
        // Segment 1 sent as segment 0: its nonce differs, so authentication fails.
        assert!(delivery
            .chunk(0, false, owner.segments()[1])
            .unwrap_err()
            .contains("authentication"));
        assert!(matches!(delivery, Delivery::Idle));
    }

    #[test]
    fn rejects_bad_releases() {
        let owner = Owner::new(3);
        let other_owner = Owner::new(3);
        // Validly signed by the owner, but not the manifest the release was made for.
        let other_manifest = Owner::new(4).package.manifest.sign(&owner.key);
        let directory = TempDir::new();
        // Each case makes a (manifest, release) pair for the delivery's key.
        type Case<'a> = (&'a str, Box<dyn Fn(&[u8]) -> (Vec<u8>, Vec<u8>) + 'a>);
        let cases: Vec<Case> = vec![
            (
                "signed by another owner",
                Box::new(|k| {
                    (
                        owner.package.signed_manifest.clone(),
                        other_owner.release(k),
                    )
                }),
            ),
            (
                "for another manifest",
                Box::new(|k| (other_manifest.clone(), owner.release(k))),
            ),
            (
                "for another key",
                Box::new(|_| {
                    (
                        owner.package.signed_manifest.clone(),
                        owner.release(RecipientKey::generate().public_key()),
                    )
                }),
            ),
            (
                "a manifest as release",
                Box::new(|_| {
                    (
                        owner.package.signed_manifest.clone(),
                        owner.package.signed_manifest.clone(),
                    )
                }),
            ),
        ];
        for (name, make) in cases {
            let mut delivery = Delivery::Idle;
            let (manifest, release) = make(&delivery.begin());
            let result = delivery.provision(&manifest, &release, &owner.public_key(), &directory.0);
            assert!(result.is_err(), "{name}");
            assert!(matches!(delivery, Delivery::Idle), "{name}");
        }
    }

    #[test]
    fn allows_one_provision_per_attestation() {
        let owner = Owner::new(3);
        let mut delivery = Delivery::Idle;
        let release = owner.release(&delivery.begin());
        let mut bad = release.clone();
        bad[10] ^= 1;
        let directory = TempDir::new();
        let manifest = &owner.package.signed_manifest;
        assert!(delivery
            .provision(manifest, &bad, &owner.public_key(), &directory.0)
            .is_err());
        assert!(delivery
            .provision(manifest, &release, &owner.public_key(), &directory.0)
            .is_err());
    }
}
