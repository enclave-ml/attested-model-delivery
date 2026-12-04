// Requests to the payload inside the VM, over vsock. Message format: docs/vm-messages.md.
package io.github.enclaveml.pvm

import android.os.ParcelFileDescriptor
import android.system.virtualmachine.VirtualMachine
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.dataformat.cbor.databind.CBORMapper
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.IOException

/** The payload answered a request with an error. */
class PayloadException(message: String) : IOException(message)

/** One vsock connection to the payload. The payload serves one connection at a time. */
internal class PayloadClient private constructor(private val socket: ParcelFileDescriptor) : AutoCloseable {
    private val input = DataInputStream(ParcelFileDescriptor.AutoCloseInputStream(socket).buffered())
    private val output = DataOutputStream(
        ParcelFileDescriptor.AutoCloseOutputStream(ParcelFileDescriptor.dup(socket.fileDescriptor)).buffered()
    )

    data class Evidence(val certificates: List<ByteArray>, val publicKey: ByteArray)

    data class LoadedModel(val modelId: String, val version: Long)

    /** Succeeds once the payload is serving. */
    fun ready() {
        request(mapOf("type" to "ready"))
    }

    /** Has the payload load the model stored by an earlier delivery. Null if none is stored. */
    fun restore(): LoadedModel? {
        val reply = request(mapOf("type" to "restore"))
        if (reply.path("model_id").isNull || reply.path("model_id").isMissingNode) return null
        return LoadedModel(reply.path("model_id").asText(), reply.path("version").asLong())
    }

    /** Has the payload make a fresh key and attest it together with [nonce]. */
    fun attest(nonce: ByteArray): Evidence {
        val reply = request(mapOf("type" to "attest", "nonce" to nonce))
        return Evidence(reply.path("certificates").map { it.binaryValue() }, reply.path("public_key").binaryValue())
    }

    /**
     * Hands over the signed manifest and key release. Returns true if the VM had this exact
     * model stored and loaded it; false if it now waits for the segments, from the first.
     */
    fun provision(manifest: Manifest, release: ByteArray): Boolean {
        val next = request(mapOf("type" to "provision", "manifest" to manifest.signed, "release" to release))
            .path("next_index").asLong()
        // The payload can also resume a delivery, but only for a release it has seen; ours is new.
        check(next == 0L || next == manifest.segmentCount) { "The payload asked to start at segment $next" }
        return next == manifest.segmentCount
    }

    /** Sends encrypted segment [index]; [final] marks the last one. */
    fun segment(index: Long, final: Boolean, ciphertext: ByteArray) {
        val next = request(mapOf("type" to "chunk", "index" to index, "final" to final, "ciphertext" to ciphertext))
            .path("next_index").asLong()
        check(next == index + 1) { "The payload asked for segment $next after segment $index" }
    }

    /** Completes [prompt], passing each piece of generated text to [onText] as it arrives. */
    fun prompt(prompt: String, maxTokens: Int, sampling: Sampling?, onText: (ByteArray) -> Unit) {
        val message = buildMap<String, Any> {
            put("type", "prompt")
            put("prompt", prompt)
            put("max_tokens", maxTokens)
            sampling?.let {
                put("temperature", it.temperature)
                it.topK?.let { k -> put("top_k", k) }
                it.topP?.let { p -> put("top_p", p) }
            }
        }
        request(message, onText)
    }

    /** Sends [message] and reads replies: `data` goes to [onData], `ok` is returned, `error` thrown. */
    private fun request(message: Map<String, Any>, onData: (ByteArray) -> Unit = {}): JsonNode {
        val body = cbor.writeValueAsBytes(message)
        output.writeInt(body.size)
        output.write(body)
        output.flush()
        while (true) {
            val length = try {
                input.readInt()
            } catch (e: EOFException) {
                throw IOException("The payload closed the connection", e)
            }
            if (length !in 0..MAX_MESSAGE_BYTES) throw IOException("The payload sent a $length byte message")
            val reply = cbor.readTree(ByteArray(length).also { input.readFully(it) })
            when (reply.path("type").asText()) {
                "data" -> onData(reply.path("text").binaryValue())
                "ok" -> return reply
                "error" -> throw PayloadException(reply.path("message").asText())
                else -> throw IOException("The payload sent an unknown reply")
            }
        }
    }

    override fun close() {
        runCatching { output.close() }
        runCatching { input.close() }
    }

    companion object {
        const val PORT = 5000L
        private const val MAX_MESSAGE_BYTES = 2 * 1024 * 1024
        private val cbor = CBORMapper()

        /** Runs [block] on a new connection to the payload in [vm]. */
        fun <T> use(vm: VirtualMachine, block: (PayloadClient) -> T): T =
            PayloadClient(vm.connectVsock(PORT)).use(block)
    }
}
