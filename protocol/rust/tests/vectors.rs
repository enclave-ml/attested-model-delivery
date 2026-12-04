//! Checks the shared test vectors, as every implementation must.

use model_delivery::{
    release, segments, Decryptor, Error, Manifest, RecipientKey, VerifiedManifest,
};
use p256::{ecdsa::VerifyingKey, pkcs8::DecodePublicKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn vectors() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../test-vectors/vectors.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn bytes(value: &Value) -> Vec<u8> {
    hex::decode(value.as_str().unwrap()).unwrap()
}

struct Fixture {
    v: Value,
    owner: VerifyingKey,
    manifest: VerifiedManifest,
    recipient: RecipientKey,
}

fn fixture() -> Fixture {
    let v = vectors();
    let owner =
        VerifyingKey::from_public_key_pem(v["owner_public_key_pem"].as_str().unwrap()).unwrap();
    let manifest = Manifest::verify(&bytes(&v["manifest"]), &owner).unwrap();
    let recipient = RecipientKey::from_private_bytes(&bytes(&v["recipient_private_key"])).unwrap();
    Fixture {
        v,
        owner,
        manifest,
        recipient,
    }
}

fn decrypt_all(key: &[u8], manifest: &Manifest, ciphertext: &[u8]) -> Result<Vec<u8>, Error> {
    let mut decryptor = Decryptor::new(key, manifest)?;
    let mut plaintext = Vec::new();
    let mut offset = 0;
    let count = manifest.chunk_count();
    for index in 0..count {
        let len = decryptor.next_len() as usize;
        plaintext.extend_from_slice(&decryptor.decrypt(
            index,
            index + 1 == count,
            &ciphertext[offset..offset + len],
        )?);
        offset += len;
    }
    assert!(decryptor.finish());
    Ok(plaintext)
}

#[test]
fn segment_nonce_and_aad_layout() {
    let f = fixture();
    let m = &f.manifest.manifest;
    for segment in f.v["segments"].as_array().unwrap() {
        let index = segment["index"].as_u64().unwrap();
        assert_eq!(segments::nonce(index).to_vec(), bytes(&segment["nonce"]));
        assert_eq!(
            segments::aad(index + 1 == m.chunk_count(), &m.sha256, m.size),
            bytes(&segment["aad"])
        );
    }
}

#[test]
fn full_path() {
    let f = fixture();
    assert_eq!(f.manifest.digest.to_vec(), bytes(&f.v["manifest_sha256"]));
    assert_eq!(
        f.recipient.public_key(),
        bytes(&f.v["recipient_public_key"])
    );
    let ciphertext = bytes(&f.v["ciphertext"]);
    assert_eq!(
        Sha256::digest(&ciphertext).to_vec(),
        f.manifest.manifest.ciphertext_sha256
    );

    let key = release::open(&bytes(&f.v["release"]), &f.owner, &f.manifest, &f.recipient).unwrap();
    assert_eq!(*key, bytes(&f.v["content_key"]));
    assert_eq!(
        decrypt_all(&key, &f.manifest.manifest, &ciphertext).unwrap(),
        bytes(&f.v["model"])
    );
}

#[test]
fn invalid_inputs_are_rejected() {
    let f = fixture();
    let bad = &f.v["invalid"];
    assert_eq!(
        Manifest::verify(&bytes(&bad["manifest_signed_by_other_owner"]), &f.owner),
        Err(Error::Signature)
    );
    assert!(matches!(
        Manifest::verify(&bytes(&bad["manifest_signed_as_release"]), &f.owner),
        Err(Error::Cose(_))
    ));
    assert!(matches!(
        release::open(
            &bytes(&f.v["manifest"]),
            &f.owner,
            &f.manifest,
            &f.recipient
        ),
        Err(Error::Cose(_))
    ));
    for name in ["release_for_other_recipient", "release_for_other_manifest"] {
        assert!(
            matches!(
                release::open(&bytes(&bad[name]), &f.owner, &f.manifest, &f.recipient),
                Err(Error::Release(_))
            ),
            "{name}"
        );
    }
    let key = bytes(&f.v["content_key"]);
    assert_eq!(
        decrypt_all(
            &key,
            &f.manifest.manifest,
            &bytes(&bad["ciphertext_tampered"])
        ),
        Err(Error::Authentication)
    );
}
