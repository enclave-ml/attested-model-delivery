//! Errors for rejected messages and segments.

use std::fmt;

/// Why a message or segment was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Not a well-formed COSE_Sign1 of the expected content type.
    Cose(&'static str),
    /// The signature is not from the owner key.
    Signature,
    /// The manifest payload is malformed or out of range.
    Manifest(&'static str),
    /// The key release is malformed, for another key or manifest, or cannot be opened.
    Release(&'static str),
    /// A segment that is not the next one, which is given.
    UnexpectedIndex(u64),
    /// A segment with the wrong length or final flag.
    WrongShape,
    /// A segment that fails authentication: modified, reordered or truncated.
    Authentication,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Cose(reason) => write!(f, "invalid COSE_Sign1: {reason}"),
            Error::Signature => write!(f, "signature is not from the owner key"),
            Error::Manifest(reason) => write!(f, "invalid manifest: {reason}"),
            Error::Release(reason) => write!(f, "invalid key release: {reason}"),
            Error::UnexpectedIndex(next) => write!(f, "expected segment {next}"),
            Error::WrongShape => write!(f, "segment has the wrong length or final flag"),
            Error::Authentication => write!(f, "segment failed authentication"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
