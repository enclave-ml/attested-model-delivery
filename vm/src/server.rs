//! The payload's request loop: accepts one host connection at a time over vsock and
//! answers its requests in order.

use std::{
    ffi::c_int,
    io::{Read, Write},
    path::PathBuf,
};

use p256::{ecdsa::VerifyingKey, pkcs8::DecodePublicKey};
use serde_bytes::ByteBuf;

use crate::{
    avf,
    delivery::{bound_challenge, Delivery},
    engine::{Engine, Sampling, DEFAULT_MAX_TOKENS},
    messages::{self, Reply, Request},
    storage,
};

pub const PORT: u32 = 5000;
const MAX_NONCE_BYTES: usize = 64;
const MAX_PROMPT_BYTES: usize = 64 * 1024;
/// Where the app puts the owner's public key (PEM). The APK is measured, so the key is too.
const OWNER_KEY_ASSET: &str = "assets/owner.pub";
/// Microdroid's mount point, used if AVF does not report one.
const DEFAULT_STORAGE: &str = "/mnt/encryptedstore";

struct Payload {
    engine: Engine,
    delivery: Delivery,
    /// The key that signs manifests and releases, or why it could not be read.
    owner: Result<VerifyingKey, String>,
    storage: PathBuf,
}

impl Payload {
    fn new() -> Self {
        let owner = load_owner_key();
        if let Err(message) = &owner {
            error!("{message}");
        }
        let storage = avf::encrypted_storage().unwrap_or_else(|| {
            warn!("AVF reports no encrypted storage; trying {DEFAULT_STORAGE}");
            PathBuf::from(DEFAULT_STORAGE)
        });
        Self {
            engine: Engine::new(),
            delivery: Delivery::Idle,
            owner,
            storage,
        }
    }

    /// Answers requests on one connection until the host closes it.
    fn serve(&mut self, stream: &mut (impl Read + Write)) {
        loop {
            let request = match messages::read(stream) {
                Ok(Some(request)) => request,
                Ok(None) => return,
                Err(error) => {
                    // The stream may be out of step, so close it.
                    error!("Invalid request: {error}");
                    send(
                        stream,
                        Reply::Error {
                            message: "invalid request".to_string(),
                        },
                    );
                    return;
                }
            };
            let reply = match self.handle(request, stream) {
                Ok(reply) => reply,
                Err(message) => {
                    error!("{message}");
                    Reply::Error { message }
                }
            };
            send(stream, reply);
        }
    }

    fn handle(&mut self, request: Request, stream: &mut impl Write) -> Result<Reply, String> {
        match request {
            Request::Ready => Ok(Reply::Done {}),
            Request::Restore => self.restore(),
            Request::Attest { nonce } => self.attest(&nonce),
            Request::Provision { manifest, release } => {
                let owner = self.owner.as_ref().map_err(Clone::clone)?;
                let (next_index, model) =
                    self.delivery
                        .provision(&manifest, &release, owner, &self.storage)?;
                if let Some(model) = model {
                    self.engine.load(model)?;
                }
                Ok(Reply::NextChunk { next_index })
            }
            Request::Chunk {
                index,
                final_chunk,
                ciphertext,
            } => {
                let (next_index, model) = self.delivery.chunk(index, final_chunk, &ciphertext)?;
                if let Some(model) = model {
                    self.engine.load(model)?;
                }
                Ok(Reply::NextChunk { next_index })
            }
            Request::Prompt {
                prompt,
                max_tokens,
                temperature,
                top_k,
                top_p,
            } => {
                if prompt.is_empty() || prompt.len() > MAX_PROMPT_BYTES {
                    return Err("the prompt is empty or too large".to_string());
                }
                let max_tokens = max_tokens.unwrap_or(DEFAULT_MAX_TOKENS);
                let sampling = Sampling {
                    temperature,
                    top_k,
                    top_p,
                };
                self.engine
                    .generate(&prompt, max_tokens, &sampling, |text| {
                        messages::write(
                            stream,
                            &Reply::Data {
                                text: ByteBuf::from(text),
                            },
                        )
                        .map_err(|e| format!("cannot send text: {e}"))
                    })?;
                Ok(Reply::Done {})
            }
        }
    }

    /// Loads the model an earlier delivery stored, if any. The server is not asked, so a
    /// revoked or replaced version still loads (docs/security.md).
    fn restore(&mut self) -> Result<Reply, String> {
        let owner = self.owner.as_ref().map_err(Clone::clone)?;
        let Some((model, manifest)) = storage::restore(&self.storage, owner)? else {
            info!("No stored model to restore");
            return Ok(Reply::Restored {
                model_id: None,
                version: None,
            });
        };
        self.engine.load(model)?;
        info!(
            "Restored the stored {} version {}",
            manifest.model_id, manifest.version
        );
        Ok(Reply::Restored {
            model_id: Some(manifest.model_id),
            version: Some(manifest.version),
        })
    }

    /// Makes a fresh key pair and attests C = SHA-256(N || e_pub).
    fn attest(&mut self, nonce: &[u8]) -> Result<Reply, String> {
        if nonce.is_empty() || nonce.len() > MAX_NONCE_BYTES {
            return Err("the nonce size is out of range".to_string());
        }
        let public_key = self.delivery.begin();
        let certificates = avf::attest(&bound_challenge(nonce, &public_key)).inspect_err(|_| {
            self.delivery = Delivery::Idle;
        })?;
        info!("Attested with {} certificates", certificates.len());
        Ok(Reply::Evidence {
            certificates: certificates.into_iter().map(ByteBuf::from).collect(),
            public_key: ByteBuf::from(public_key),
        })
    }
}

fn load_owner_key() -> Result<VerifyingKey, String> {
    let path = avf::apk_contents()
        .ok_or("AVF reports no APK contents")?
        .join(OWNER_KEY_ASSET);
    let pem = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read the owner key {}: {e}", path.display()))?;
    VerifyingKey::from_public_key_pem(&pem)
        .map_err(|_| format!("{OWNER_KEY_ASSET} is not a P-256 public key"))
}

/// Sends a reply. A failure means the host has gone, so it is only logged.
fn send(stream: &mut impl Write, reply: Reply) {
    if let Err(error) = messages::write(stream, &reply) {
        error!("Cannot send a reply: {error}");
    }
}

/// Serves the host until the VM stops.
pub fn run() -> c_int {
    #[cfg(target_os = "android")]
    let listener = vsock::VsockListener::bind_with_cid_port(vsock::VMADDR_CID_ANY, PORT);
    #[cfg(not(target_os = "android"))]
    let listener = std::net::TcpListener::bind(("127.0.0.1", PORT as u16));
    let listener = match listener {
        Ok(listener) => listener,
        Err(error) => {
            error!("Cannot listen on port {PORT}: {error}");
            return 1;
        }
    };
    let mut payload = Payload::new();
    avf::notify_ready();
    info!("Listening on vsock port {PORT}");
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => payload.serve(&mut stream),
            Err(error) => error!("Cannot accept a connection: {error}"),
        }
    }
}
