//! COSE_Sign1 (RFC 9052) with ES256.

use coset::{iana, CoseSign1, CoseSign1Builder, HeaderBuilder, TaggedCborSerializable};
use p256::ecdsa::{
    signature::{Signer, Verifier},
    Signature, SigningKey, VerifyingKey,
};
use serde::{de::DeserializeOwned, Serialize};

use crate::{Error, Result};

fn header(content_type: &str) -> coset::Header {
    HeaderBuilder::new()
        .algorithm(iana::Algorithm::ES256)
        .content_type(content_type.to_string())
        .build()
}

/// Signs the CBOR encoding of `payload`. Returns a tagged COSE_Sign1.
pub fn sign<T: Serialize>(payload: &T, content_type: &str, key: &SigningKey) -> Vec<u8> {
    let mut body = Vec::new();
    ciborium::into_writer(payload, &mut body).expect("CBOR encoding to a Vec cannot fail");
    CoseSign1Builder::new()
        .protected(header(content_type))
        .payload(body)
        .create_signature(b"", |data| {
            let signature: Signature = key.sign(data);
            signature.to_bytes().to_vec()
        })
        .build()
        .to_tagged_vec()
        .expect("COSE encoding to a Vec cannot fail")
}

/// Verifies a tagged COSE_Sign1 of `content_type` and decodes its CBOR payload.
pub fn verify<T: DeserializeOwned>(
    bytes: &[u8],
    content_type: &str,
    key: &VerifyingKey,
) -> Result<T> {
    let message =
        CoseSign1::from_tagged_slice(bytes).map_err(|_| Error::Cose("not a tagged COSE_Sign1"))?;
    // The protected header must hold exactly the algorithm and content type.
    if message.protected.header != header(content_type) {
        return Err(Error::Cose("unexpected algorithm or content type"));
    }
    message
        .verify_signature(b"", |signature, data| {
            let signature = Signature::from_slice(signature).map_err(|_| ())?;
            key.verify(data, &signature).map_err(|_| ())
        })
        .map_err(|_| Error::Signature)?;
    let payload = message.payload.ok_or(Error::Cose("no payload"))?;
    ciborium::from_reader(payload.as_slice()).map_err(|_| Error::Cose("malformed payload"))
}
