//! The key release: the content key sealed with HPKE (RFC 9180) to the TEE's key, signed
//! by the owner.

use hpke::{
    aead::AesGcm256, kdf::HkdfSha256, kem::DhP256HkdfSha256, Deserializable, Kem, OpModeR, OpModeS,
    Serializable,
};
use p256::ecdsa::{SigningKey, VerifyingKey};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{cose, Error, Result, VerifiedManifest};

pub const RELEASE_TYPE: &str = "application/pvm-key-release";
pub const HPKE_INFO: &[u8] = b"pvm-key-release-v1";

type HpkeKem = DhP256HkdfSha256;

#[derive(Serialize, Deserialize)]
struct Release {
    #[serde(with = "serde_bytes")]
    pvm_key: Vec<u8>,
    #[serde(with = "serde_bytes")]
    enc: Vec<u8>,
    #[serde(with = "serde_bytes")]
    wrapped_key: Vec<u8>,
    #[serde(with = "serde_bytes")]
    manifest_sha256: Vec<u8>,
}

/// The recipient's HPKE key pair. In the protocol it is fresh for every attestation.
pub struct RecipientKey {
    private: <HpkeKem as Kem>::PrivateKey,
    public: Vec<u8>,
}

impl RecipientKey {
    pub fn generate() -> Self {
        let (private, public) = HpkeKem::gen_keypair(&mut OsRng);
        Self {
            private,
            public: public.to_bytes().to_vec(),
        }
    }

    /// From a 32-byte P-256 private scalar.
    pub fn from_private_bytes(bytes: &[u8]) -> Result<Self> {
        let private = <HpkeKem as Kem>::PrivateKey::from_bytes(bytes)
            .map_err(|_| Error::Release("invalid recipient private key"))?;
        let public = HpkeKem::sk_to_pk(&private).to_bytes().to_vec();
        Ok(Self { private, public })
    }

    /// The 65-byte uncompressed public point.
    pub fn public_key(&self) -> &[u8] {
        &self.public
    }
}

/// Seals `content_key` to `recipient_public_key` for the manifest with `manifest_digest`,
/// and signs the release.
pub fn seal(
    content_key: &[u8],
    manifest_digest: &[u8; 32],
    recipient_public_key: &[u8],
    owner: &SigningKey,
) -> Result<Vec<u8>> {
    let recipient = <HpkeKem as Kem>::PublicKey::from_bytes(recipient_public_key)
        .map_err(|_| Error::Release("recipient key is not a P-256 point"))?;
    let (enc, wrapped_key) = hpke::single_shot_seal::<AesGcm256, HkdfSha256, HpkeKem, _>(
        &OpModeS::Base,
        &recipient,
        HPKE_INFO,
        content_key,
        manifest_digest,
        &mut OsRng,
    )
    .map_err(|_| Error::Release("HPKE seal failed"))?;
    Ok(cose::sign(
        &Release {
            pvm_key: recipient_public_key.to_vec(),
            enc: enc.to_bytes().to_vec(),
            wrapped_key,
            manifest_sha256: manifest_digest.to_vec(),
        },
        RELEASE_TYPE,
        owner,
    ))
}

/// Verifies a release for this recipient and manifest and returns the content key.
pub fn open(
    signed: &[u8],
    owner: &VerifyingKey,
    manifest: &VerifiedManifest,
    recipient: &RecipientKey,
) -> Result<Zeroizing<Vec<u8>>> {
    let release: Release = cose::verify(signed, RELEASE_TYPE, owner)?;
    if release.pvm_key != recipient.public {
        return Err(Error::Release("for another recipient key"));
    }
    if release.manifest_sha256 != manifest.digest {
        return Err(Error::Release("for another manifest"));
    }
    let enc = <HpkeKem as Kem>::EncappedKey::from_bytes(&release.enc)
        .map_err(|_| Error::Release("invalid encapsulated key"))?;
    hpke::single_shot_open::<AesGcm256, HkdfSha256, HpkeKem>(
        &OpModeR::Base,
        &recipient.private,
        &enc,
        HPKE_INFO,
        &release.wrapped_key,
        &manifest.digest,
    )
    .map(Zeroizing::new)
    .map_err(|_| Error::Release("cannot open the content key"))
}
