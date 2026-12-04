//! Keeping the decrypted model in the VM's encrypted storage, and loading it from there.
//!
//! The storage is encrypted but not integrity protected, and the host holds its backing file.
//! So the stored manifest's signature and the model's hash are checked right before each load,
//! and llama.cpp then reads the model once into VM memory (see engine.rs). Only the short time
//! between the two reads is left; docs/security.md describes it, and what restoring offline
//! does not check.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use model_delivery::Manifest;
use p256::ecdsa::VerifyingKey;
use sha2::{Digest, Sha256};

const MODEL_FILE: &str = "model.gguf";
const MANIFEST_FILE: &str = "manifest.cose";
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;

/// A stored model whose bytes matched its manifest when this value was made.
#[derive(Debug)]
pub struct VerifiedModel {
    path: PathBuf,
}

impl VerifiedModel {
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(test)]
    pub fn bytes(&self) -> Vec<u8> {
        fs::read(&self.path).unwrap()
    }
}

fn create_private(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
}

/// A model being received into a temporary file, removed on drop unless committed.
pub struct ModelFile {
    directory: PathBuf,
    temporary: PathBuf,
    file: File,
    manifest: Manifest,
    committed: bool,
}

impl ModelFile {
    /// Prepares to receive the model `manifest` describes in `directory`.
    pub fn create(directory: &Path, manifest: &Manifest) -> Result<Self, String> {
        let available = free_space(directory)?;
        if available < manifest.size {
            return Err(format!(
                "encrypted storage has {available} bytes free, the model needs {}",
                manifest.size
            ));
        }
        let temporary = directory.join(format!("{MODEL_FILE}.tmp"));
        let file =
            create_private(&temporary).map_err(|e| format!("cannot create the model file: {e}"))?;
        Ok(Self {
            directory: directory.to_path_buf(),
            temporary,
            file,
            manifest: manifest.clone(),
            committed: false,
        })
    }

    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        self.file.write_all(data)
    }

    /// Stores the model and its signed manifest, then checks what was stored.
    pub fn commit(mut self, signed_manifest: &[u8]) -> Result<VerifiedModel, String> {
        let manifest_temporary = self.directory.join(format!("{MANIFEST_FILE}.tmp"));
        let result: io::Result<()> = (|| {
            self.file.sync_all()?;
            let mut manifest = create_private(&manifest_temporary)?;
            manifest.write_all(signed_manifest)?;
            manifest.sync_all()?;
            fs::rename(&self.temporary, self.directory.join(MODEL_FILE))?;
            self.committed = true;
            fs::rename(&manifest_temporary, self.directory.join(MANIFEST_FILE))?;
            File::open(&self.directory)?.sync_all()
        })();
        result.map_err(|e| format!("cannot store the model: {e}"))?;
        // The segments were checked as they were decrypted, but the host could have changed
        // the storage since: check the stored bytes too.
        verify(&self.directory.join(MODEL_FILE), &self.manifest)
    }
}

impl Drop for ModelFile {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.temporary);
        }
    }
}

/// Loads the stored model without the server: checks the stored manifest with the owner's
/// key, and the model against it. `None` if nothing is stored.
///
/// This cannot tell whether the owner still offers this version, or has revoked it: the
/// host could also have put back an older copy the owner signed. See docs/security.md.
pub fn restore(
    directory: &Path,
    owner: &VerifyingKey,
) -> Result<Option<(VerifiedModel, Manifest)>, String> {
    let Some(signed_manifest) = read_manifest(directory)? else {
        return Ok(None);
    };
    let manifest = Manifest::verify(&signed_manifest, owner)
        .map_err(|e| format!("the stored manifest is not valid: {e}"))?
        .manifest;
    let model = verify(&directory.join(MODEL_FILE), &manifest)?;
    Ok(Some((model, manifest)))
}

/// Loads the stored model if it is the one `signed_manifest` describes. `None` if nothing is
/// stored or a different version is. The caller has verified `signed_manifest`.
pub fn load(
    directory: &Path,
    signed_manifest: &[u8],
    manifest: &Manifest,
) -> Result<Option<VerifiedModel>, String> {
    if read_manifest(directory)?.as_deref() != Some(signed_manifest) {
        return Ok(None);
    }
    verify(&directory.join(MODEL_FILE), manifest).map(Some)
}

/// The stored signed manifest, or `None` if there is none.
fn read_manifest(directory: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match File::open(directory.join(MANIFEST_FILE)) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot open the stored manifest: {e}")),
    };
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read the stored manifest: {e}"))?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err("the stored manifest is too large".to_string());
    }
    Ok(Some(bytes))
}

/// Checks the file's size and SHA-256 against the manifest.
fn verify(path: &Path, manifest: &Manifest) -> Result<VerifiedModel, String> {
    let file = File::open(path).map_err(|e| format!("cannot open the stored model: {e}"))?;
    let mut hash = Sha256::new();
    // One byte more than expected is enough to tell the file is too long.
    let size = io::copy(&mut file.take(manifest.size + 1), &mut hash)
        .map_err(|e| format!("cannot read the stored model: {e}"))?;
    if size != manifest.size || hash.finalize()[..] != manifest.sha256[..] {
        return Err("the stored model does not match its manifest".to_string());
    }
    Ok(VerifiedModel {
        path: path.to_path_buf(),
    })
}

/// Deletes the stored model, to make room for another version.
pub fn remove(directory: &Path) -> Result<(), String> {
    for name in [MANIFEST_FILE, MODEL_FILE] {
        match fs::remove_file(directory.join(name)) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot delete the stored {name}: {e}")),
        }
    }
    Ok(())
}

/// Bytes available to the payload in `directory`.
fn free_space(directory: &Path) -> Result<u64, String> {
    let path = std::ffi::CString::new(directory.as_os_str().as_encoded_bytes())
        .map_err(|_| "storage path contains a NUL byte".to_string())?;
    let mut status: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut status) } != 0 {
        return Err(format!(
            "cannot read storage size: {}",
            io::Error::last_os_error()
        ));
    }
    Ok((status.f_bavail as u64).saturating_mul(status.f_frsize as u64))
}
