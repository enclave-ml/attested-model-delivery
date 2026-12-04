//! Round trips: package, seal, open and decrypt, and the ways each step rejects bad input.

use model_delivery::{package, release, Decryptor, Error, Manifest, RecipientKey};
use p256::ecdsa::SigningKey;
use rand_core::OsRng;

fn model() -> Vec<u8> {
    (0..1000u32).map(|i| i as u8).collect()
}

#[test]
fn package_seal_open_decrypt() {
    let owner = SigningKey::random(&mut OsRng);
    let package = package(&model(), "test", 3, 64, &owner);
    let manifest = Manifest::verify(&package.signed_manifest, owner.verifying_key()).unwrap();
    assert_eq!(manifest.manifest, package.manifest);
    assert_eq!(
        package.ciphertext.len() as u64,
        manifest.manifest.ciphertext_size()
    );

    let recipient = RecipientKey::generate();
    let signed = release::seal(
        &*package.content_key,
        &manifest.digest,
        recipient.public_key(),
        &owner,
    )
    .unwrap();
    let key = release::open(&signed, owner.verifying_key(), &manifest, &recipient).unwrap();

    let mut decryptor = Decryptor::new(&key, &manifest.manifest).unwrap();
    let count = manifest.manifest.chunk_count();
    let mut plaintext = Vec::new();
    for (index, segment) in package.ciphertext.chunks(64 + 16).enumerate() {
        plaintext.extend_from_slice(
            &decryptor
                .decrypt(index as u64, index as u64 + 1 == count, segment)
                .unwrap(),
        );
    }
    assert!(decryptor.finish());
    assert_eq!(plaintext, model());
}

#[test]
fn shape_errors_keep_the_transfer_going() {
    let owner = SigningKey::random(&mut OsRng);
    let package = package(&model(), "test", 3, 64, &owner);
    let segments: Vec<_> = package.ciphertext.chunks(80).collect();
    let mut decryptor = Decryptor::new(&*package.content_key, &package.manifest).unwrap();
    assert_eq!(
        decryptor.decrypt(1, false, segments[1]).unwrap_err(),
        Error::UnexpectedIndex(0)
    );
    assert_eq!(
        decryptor.decrypt(0, true, segments[0]).unwrap_err(),
        Error::WrongShape
    );
    assert_eq!(
        decryptor.decrypt(0, false, segments[1]).unwrap_err(),
        Error::Authentication
    );
    assert!(decryptor.decrypt(0, false, segments[0]).is_ok());
}
