//! Host <-> payload messages over vsock: a u32 big-endian length, then one CBOR map with a
//! `type` field. Every request gets any number of `data` replies, then `ok` or `error`.
//! See docs/vm-messages.md.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

/// Largest message: a 1 MiB segment plus its tag and CBOR overhead.
const MAX_MESSAGE_BYTES: usize = MAX_SEGMENT_BYTES as usize + 1024;
/// Largest segment the payload accepts.
pub const MAX_SEGMENT_BYTES: u32 = 1024 * 1024;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Answered with `ok` once the payload is serving.
    Ready,
    /// Load the model stored by an earlier delivery, without the server.
    Restore,
    /// Make a fresh key pair and attest it together with the server's nonce.
    Attest { nonce: ByteBuf },
    /// The signed manifest and key release (both COSE_Sign1).
    Provision { manifest: ByteBuf, release: ByteBuf },
    /// One encrypted segment of the model.
    Chunk {
        index: u64,
        #[serde(rename = "final")]
        final_chunk: bool,
        ciphertext: ByteBuf,
    },
    /// Text to complete. The host applies the model's chat template.
    Prompt {
        prompt: String,
        max_tokens: Option<u32>,
        temperature: Option<f32>,
        top_k: Option<u32>,
        top_p: Option<f32>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    /// A piece of generated text. It may end inside a UTF-8 character.
    Data {
        text: ByteBuf,
    },
    Error {
        message: String,
    },
    #[serde(rename = "ok")]
    Done {},
    #[serde(rename = "ok")]
    Evidence {
        certificates: Vec<ByteBuf>,
        public_key: ByteBuf,
    },
    #[serde(rename = "ok")]
    NextChunk {
        next_index: u64,
    },
    /// The restored model, or both fields `null` if none is stored.
    #[serde(rename = "ok")]
    Restored {
        model_id: Option<String>,
        version: Option<u64>,
    },
}

/// Reads the next request. `Ok(None)` once the host closes the connection.
pub fn read(reader: &mut impl Read) -> io::Result<Option<Request>> {
    let mut length = [0u8; 4];
    match reader.read_exact(&mut length) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut message = vec![0u8; length];
    reader.read_exact(&mut message)?;
    ciborium::from_reader(message.as_slice())
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))
}

pub fn write(writer: &mut impl Write, reply: &Reply) -> io::Result<()> {
    let mut message = Vec::new();
    ciborium::into_writer(reply, &mut message)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    writer.write_all(&(message.len() as u32).to_be_bytes())?;
    writer.write_all(&message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ciborium::Value;

    fn framed(entries: Vec<(&str, Value)>) -> Vec<u8> {
        let map = Value::Map(entries.into_iter().map(|(k, v)| (k.into(), v)).collect());
        let mut body = Vec::new();
        ciborium::into_writer(&map, &mut body).unwrap();
        [&(body.len() as u32).to_be_bytes()[..], &body].concat()
    }

    #[test]
    fn reads_requests() {
        let message = framed(vec![
            ("type", "chunk".into()),
            ("index", 2.into()),
            ("final", true.into()),
            ("ciphertext", Value::Bytes(vec![1, 2])),
        ]);
        let request = read(&mut message.as_slice()).unwrap().unwrap();
        assert!(matches!(
            request,
            Request::Chunk { index: 2, final_chunk: true, ref ciphertext } if ciphertext.as_slice() == [1, 2]
        ));
    }

    #[test]
    fn max_tokens_is_optional() {
        let message = framed(vec![("type", "prompt".into()), ("prompt", "hi".into())]);
        let request = read(&mut message.as_slice()).unwrap().unwrap();
        assert!(matches!(
            request,
            Request::Prompt {
                max_tokens: None,
                ..
            }
        ));
    }

    #[test]
    fn reads_sampling() {
        let message = framed(vec![
            ("type", "prompt".into()),
            ("prompt", "hi".into()),
            ("temperature", Value::Float(0.7)),
            ("top_k", 20.into()),
        ]);
        let request = read(&mut message.as_slice()).unwrap().unwrap();
        assert!(matches!(
            request,
            Request::Prompt {
                temperature: Some(t),
                top_k: Some(20),
                top_p: None,
                ..
            } if (t - 0.7).abs() < 1e-6
        ));
    }

    #[test]
    fn end_of_stream_is_none() {
        assert!(read(&mut &[][..]).unwrap().is_none());
    }

    #[test]
    fn accepts_indefinite_length_maps() {
        // Jackson, used by the Android library, writes maps as 0xBF ... 0xFF.
        let body = [&[0xBF, 0x64][..], b"type", &[0x65], b"ready", &[0xFF]].concat();
        let message = [&(body.len() as u32).to_be_bytes()[..], &body].concat();
        assert!(matches!(
            read(&mut message.as_slice()).unwrap(),
            Some(Request::Ready)
        ));
    }

    #[test]
    fn rejects_unknown_and_oversize_requests() {
        let message = framed(vec![("type", "reboot".into())]);
        assert!(read(&mut message.as_slice()).is_err());
        let oversize = ((MAX_MESSAGE_BYTES + 1) as u32).to_be_bytes();
        assert!(read(&mut &oversize[..]).is_err());
    }

    #[test]
    fn replies_are_length_prefixed_maps() {
        let mut output = Vec::new();
        write(&mut output, &Reply::NextChunk { next_index: 5 }).unwrap();
        let length = u32::from_be_bytes(output[..4].try_into().unwrap()) as usize;
        assert_eq!(length, output.len() - 4);
        let value: Value = ciborium::from_reader(&output[4..]).unwrap();
        let expected = vec![
            ("type".into(), "ok".into()),
            ("next_index".into(), 5.into()),
        ];
        assert_eq!(value, Value::Map(expected));
    }
}
