// Settings for a PrivateModel.
package io.github.enclaveml.pvm

import android.util.Log

data class PrivateModelConfig(
    /** The model delivery server, for example `https://127.0.0.1:8443`. */
    val serverUrl: String,
    /** Asset holding the CA certificate the server's TLS certificate must chain to. Null trusts the system CAs. */
    val serverCaAsset: String? = null,
    /** Name of the VM instance. Its encrypted storage, with the delivered model, lives as long as the VM. */
    val vmName: String = "private-model",
    val memoryBytes: Long = 4L * 1024 * 1024 * 1024,
    /** Encrypted storage for the model. Must hold the decrypted model. */
    val storageBytes: Long = 768L * 1024 * 1024,
    /**
     * Runs a debuggable VM whose console and log go to [log]. A debuggable VM is not confidential, and
     * a server with the default policy refuses to release keys to it. Changing it requires a reset.
     */
    val debug: Boolean = false,
    /** Receives progress messages and, in debug mode, the VM's output. Called from background threads. */
    val log: (String) -> Unit = { Log.i("PrivateModel", it) },
)
