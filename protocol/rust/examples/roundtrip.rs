//! The whole delivery path in one process, no device or server needed:
//!
//!     cargo run --example roundtrip
//!
//! The owner packages a model, the TEE makes a recipient key, the owner seals the
//! content key to it, and the TEE opens it and decrypts the model.

use model_delivery::{package, release, Decryptor, Manifest, RecipientKey};
use p256::ecdsa::SigningKey;
use rand_core::OsRng;

fn main() -> Result<(), model_delivery::Error> {
    let model = b"weights of a very small model".repeat(100);

    // Owner, once per model version.
    let owner = SigningKey::random(&mut OsRng);
    let package = package(&model, "tiny", 1, 1024, &owner);
    println!(
        "packaged {} bytes into {} segments",
        model.len(),
        package.manifest.chunk_count()
    );

    // TEE: a fresh key, which attestation evidence would bind to the server's nonce.
    let recipient = RecipientKey::generate();

    // Owner, after verifying the evidence.
    let manifest = Manifest::verify(&package.signed_manifest, owner.verifying_key())?;
    let signed_release = release::seal(
        &*package.content_key,
        &manifest.digest,
        recipient.public_key(),
        &owner,
    )?;

    // TEE: open the content key and decrypt the segments relayed by the host.
    let key = release::open(
        &signed_release,
        owner.verifying_key(),
        &manifest,
        &recipient,
    )?;
    let mut decryptor = Decryptor::new(&key, &manifest.manifest)?;
    let count = manifest.manifest.chunk_count();
    let mut plaintext = Vec::new();
    let mut offset = 0;
    for index in 0..count {
        let len = decryptor.next_len() as usize;
        plaintext.extend_from_slice(&decryptor.decrypt(
            index,
            index + 1 == count,
            &package.ciphertext[offset..offset + len],
        )?);
        offset += len;
    }
    assert!(decryptor.finish(), "model does not match the manifest");
    assert_eq!(plaintext, model);
    println!("decrypted and verified {} bytes", plaintext.len());
    Ok(())
}
