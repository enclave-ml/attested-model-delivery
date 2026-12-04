/*
 * Link-time stub for AVF's libvm_payload.so, which the NDK does not ship.
 * The payload links against it; inside the VM the real library is used.
 * Never package the built stub into an APK: it would shadow the real one.
 */
void AVmPayload_notifyPayloadReady() {}
void AVmPayload_runVsockRpcServer() {}
void AVmPayload_getVmInstanceSecret() {}
void AVmPayload_getDiceAttestationChain() {}
void AVmPayload_getDiceAttestationCdi() {}
void AVmPayload_getApkContentsPath() {}
void AVmPayload_getEncryptedStoragePath() {}
void AVmPayload_requestAttestation() {}
void AVmAttestationResult_getPrivateKey() {}
void AVmAttestationResult_sign() {}
void AVmAttestationResult_free() {}
void AVmAttestationStatus_toString() {}
void AVmAttestationResult_getCertificateCount() {}
void AVmAttestationResult_getCertificateAt() {}
void AVmPayload_writeRollbackProtectedSecret() {}
void AVmPayload_readRollbackProtectedSecret() {}
void AVmPayload_isNewInstance() {}
