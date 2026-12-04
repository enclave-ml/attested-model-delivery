//! Safe wrappers for the parts of AVF's `libvm_payload` (`vm_payload.h`) the payload uses.

use std::{
    ffi::{c_char, c_int, CStr, OsStr},
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    ptr,
};

#[repr(C)]
struct AttestationResult {
    _private: [u8; 0],
}

extern "C" {
    fn AVmPayload_notifyPayloadReady();
    fn AVmPayload_getEncryptedStoragePath() -> *const c_char;
    fn AVmPayload_getApkContentsPath() -> *const c_char;
    fn AVmPayload_requestAttestation(
        challenge: *const u8,
        challenge_size: usize,
        result: *mut *mut AttestationResult,
    ) -> c_int;
    fn AVmAttestationResult_free(result: *mut AttestationResult);
    fn AVmAttestationStatus_toString(status: c_int) -> *const c_char;
    fn AVmAttestationResult_getCertificateCount(result: *const AttestationResult) -> usize;
    fn AVmAttestationResult_getCertificateAt(
        result: *const AttestationResult,
        index: usize,
        data: *mut u8,
        size: usize,
    ) -> usize;
}

/// Tells the host that the payload accepts connections.
pub fn notify_ready() {
    unsafe { AVmPayload_notifyPayloadReady() }
}

/// Mount point of the VM's encrypted storage, or `None` when the VM has none.
pub fn encrypted_storage() -> Option<PathBuf> {
    unsafe { path(AVmPayload_getEncryptedStoragePath()) }
}

/// Read-only directory holding the unzipped contents of the app's APK.
pub fn apk_contents() -> Option<PathBuf> {
    unsafe { path(AVmPayload_getApkContentsPath()) }
}

unsafe fn path(raw: *const c_char) -> Option<PathBuf> {
    (!raw.is_null()).then(|| PathBuf::from(OsStr::from_bytes(CStr::from_ptr(raw).to_bytes())))
}

/// Requests platform attestation over `challenge`. Returns the certificate chain, leaf first.
pub fn attest(challenge: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut result = ptr::null_mut();
    let status =
        unsafe { AVmPayload_requestAttestation(challenge.as_ptr(), challenge.len(), &mut result) };
    if status != 0 {
        let reason = unsafe { CStr::from_ptr(AVmAttestationStatus_toString(status)) };
        return Err(format!(
            "attestation failed: {} ({status})",
            reason.to_string_lossy()
        ));
    }
    if result.is_null() {
        return Err("attestation returned no result".to_string());
    }
    let chain = certificates(result);
    unsafe { AVmAttestationResult_free(result) };
    chain
}

/// Copies the certificate chain out of a successful result.
fn certificates(result: *const AttestationResult) -> Result<Vec<Vec<u8>>, String> {
    let count = unsafe { AVmAttestationResult_getCertificateCount(result) };
    if count < 2 {
        return Err(format!("attestation returned {count} certificates"));
    }
    (0..count)
        .map(|index| {
            let size =
                unsafe { AVmAttestationResult_getCertificateAt(result, index, ptr::null_mut(), 0) };
            let mut certificate = vec![0u8; size];
            let copied = unsafe {
                AVmAttestationResult_getCertificateAt(result, index, certificate.as_mut_ptr(), size)
            };
            if size == 0 || copied != size {
                return Err(format!("certificate {index} could not be read"));
            }
            Ok(certificate)
        })
        .collect()
}
