// The library's entry point: a model that runs inside a protected VM on this device.
package io.github.enclaveml.pvm

import android.content.Context
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.trySendBlocking
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * A model that runs inside a protected VM. The VM attests itself to the delivery server, which
 * releases the model's key only to an approved VM. The app downloads and relays the encrypted
 * model but never sees the key or the decrypted weights.
 *
 * Operations run one at a time; a call waits for the one before it to finish.
 */
class PrivateModel(context: Context, private val config: PrivateModelConfig) : AutoCloseable {
    sealed interface Status {
        data object Stopped : Status
        data object Starting : Status
        data class Downloading(val bytes: Long, val total: Long) : Status
        data object Attesting : Status
        data class Delivering(val segment: Long, val total: Long) : Status
        data class Ready(val modelId: String, val version: Long) : Status
        data class Failed(val message: String) : Status
    }

    companion object {
        /**
         * Why a PrivateModel cannot run on this device, or null if it can: no protected VMs, the
         * VM permission not granted, or no owner key in the app's assets.
         */
        fun unavailableReason(context: Context): String? = VmHost.unavailableReason(context)
    }

    private val appContext = context.applicationContext
    private val mutex = Mutex()
    private val host = VmHost(appContext, config) { reason ->
        loaded = null
        _status.value = Status.Failed(reason)
    }
    private val server = DeliveryServer(appContext, config)
    private val download = ModelDownload(File(appContext.filesDir, "private-model/${config.vmName}"))
    private val _status = MutableStateFlow<Status>(Status.Stopped)

    @Volatile
    private var loaded: PayloadClient.LoadedModel? = null

    val status: StateFlow<Status> = _status.asStateFlow()

    /**
     * Makes sure a model is loaded: starts the VM, which loads the model it stored earlier,
     * without the server. The first time, or if the stored copy is damaged, the VM attests itself
     * and the model is downloaded and delivered. [update] gets a newer version.
     */
    suspend fun ensureLoaded() = operation {
        startVm()
        if (loaded == null) loaded = restore()
        if (loaded == null) deliver(server.manifest())
        ready()
    }

    /** Asks the server for its current model and delivers it if it differs from the loaded one. */
    suspend fun update() = operation {
        startVm()
        val manifest = server.manifest()
        val current = loaded
        if (current == null || current.modelId != manifest.modelId || current.version != manifest.version) {
            deliver(manifest)
        }
        ready()
    }

    /**
     * Completes [prompt] and emits the text as it is generated. The prompt is passed to the model as
     * is, so apply the model's chat template first. Without [sampling], the model always takes the
     * likeliest token, so the same prompt gets the same answer.
     */
    fun generate(prompt: String, maxTokens: Int = 128, sampling: Sampling? = null): Flow<String> = channelFlow {
        require(prompt.isNotEmpty()) { "The prompt is empty" }
        mutex.withLock {
            withContext(Dispatchers.IO) {
                check(loaded != null) { "No model is loaded; call ensureLoaded() first" }
                val text = Utf8Pieces()
                payload { client ->
                    client.prompt(prompt, maxTokens, sampling) { piece ->
                        text.decode(piece).takeIf { it.isNotEmpty() }?.let { trySendBlocking(it).getOrThrow() }
                    }
                }
                text.finish().takeIf { it.isNotEmpty() }?.let { send(it) }
            }
        }
    }

    /** Stops the VM. The model stays in its encrypted storage, for [ensureLoaded] to restore. */
    suspend fun stop() = operation {
        host.stop()
        loaded = null
        _status.value = Status.Stopped
    }

    /** Deletes the VM, with the model stored in it, and the downloaded encrypted model. */
    suspend fun reset() = operation {
        host.delete()
        download.delete()
        loaded = null
        _status.value = Status.Stopped
        config.log("Deleted the VM and the downloaded model")
    }

    /** Stops the VM without waiting. */
    override fun close() {
        runCatching { host.vm?.stop() }
        loaded = null
        _status.value = Status.Stopped
    }

    /** Runs [block] on a background thread, one operation at a time, reporting failures in [status]. */
    private suspend fun <T> operation(block: () -> T): T = mutex.withLock {
        withContext(Dispatchers.IO) {
            try {
                block()
            } catch (e: Exception) {
                _status.value = Status.Failed(e.message ?: e.javaClass.simpleName)
                throw e
            }
        }
    }

    private fun startVm() {
        if (host.isRunning) return
        loaded = null
        _status.value = Status.Starting
        host.start()
    }

    private fun ready() {
        val model = checkNotNull(loaded)
        _status.value = Status.Ready(model.modelId, model.version)
    }

    private fun <T> payload(block: (PayloadClient) -> T): T =
        PayloadClient.use(checkNotNull(host.vm) { "The VM is not running" }, block)

    /** Has the VM load its stored model. Null if it has none, or it is damaged. */
    private fun restore(): PayloadClient.LoadedModel? = try {
        payload { it.restore() }?.also { config.log("The VM loaded its stored ${it.modelId} version ${it.version}") }
    } catch (e: PayloadException) {
        config.log("The VM cannot use its stored model (${e.message}); getting it again")
        null
    }

    /** Attests the VM and has it load [manifest]'s model: from its storage, or streamed in. */
    private fun deliver(manifest: Manifest) {
        _status.value = Status.Attesting
        val session = server.openSession(manifest)
        val evidence = payload { it.attest(session.nonce) }
        val release = server.attest(session, evidence)
        config.log("The server accepted the VM's attestation and released the key")

        val loadedFromStorage = payload { it.provision(manifest, release) }
        if (loadedFromStorage) {
            config.log("The VM loaded its stored copy of ${manifest.modelId} version ${manifest.version}")
        } else {
            config.log("Downloading ${manifest.modelId} version ${manifest.version}")
            download.download(server, manifest) { bytes, size -> _status.value = Status.Downloading(bytes, size) }
            val total = manifest.segmentCount
            payload { client ->
                download.segments(manifest).use { segments ->
                    for (index in 0 until total) {
                        _status.value = Status.Delivering(index, total)
                        client.segment(index, index == total - 1, segments.read(index))
                    }
                }
            }
            config.log("The VM decrypted, verified and stored the model")
        }
        loaded = PayloadClient.LoadedModel(manifest.modelId, manifest.version)
    }
}

/**
 * How the model picks each token: at random among the likeliest ones, narrowed to the [topK]
 * likeliest and to those making up [topP] of the probability. Use your model's recommended values.
 */
data class Sampling(val temperature: Float, val topK: Int? = null, val topP: Float? = null)
