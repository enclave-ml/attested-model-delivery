// The fields of a signed model manifest, read by the host without checking the signature.
package io.github.enclaveml.pvm

import com.fasterxml.jackson.dataformat.cbor.databind.CBORMapper

/**
 * The owner-signed manifest of one encrypted model version (docs/protocol.md). The host only
 * reads it to download and split the ciphertext; the payload verifies the signature.
 */
internal class Manifest(val signed: ByteArray) {
    private val fields = cbor.readTree(cbor.readTree(signed)[2].binaryValue())

    val modelId: String = fields.path("model_id").asText()
    val version: Long = fields.path("version").asLong()
    val size: Long = fields.path("size").asLong()
    val segmentBytes: Int = fields.path("chunk_bytes").asInt()
    val ciphertextSha256: ByteArray = fields.path("ciphertext_sha256").binaryValue()

    init {
        require(size > 0 && segmentBytes > 0 && ciphertextSha256.size == 32) { "Malformed manifest" }
    }

    val segmentCount: Long get() = (size + segmentBytes - 1) / segmentBytes

    val ciphertextSize: Long get() = size + segmentCount * TAG_BYTES

    /** Offset of segment [index] in the ciphertext; every segment before it is full size. */
    fun segmentOffset(index: Long): Long = index * (segmentBytes + TAG_BYTES)

    /** Length of segment [index]: its plaintext plus the AES-GCM tag. */
    fun segmentLength(index: Long): Int = (minOf(segmentBytes.toLong(), size - index * segmentBytes) + TAG_BYTES).toInt()

    companion object {
        private const val TAG_BYTES = 16
        private val cbor = CBORMapper()
    }
}
