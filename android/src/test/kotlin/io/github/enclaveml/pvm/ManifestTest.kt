// Tests for reading manifest fields and segment positions.
package io.github.enclaveml.pvm

import com.fasterxml.jackson.dataformat.cbor.databind.CBORMapper
import org.junit.Assert.assertEquals
import org.junit.Test

class ManifestTest {
    private val cbor = CBORMapper()

    /** A COSE_Sign1-shaped array around the manifest fields. The host does not check the signature. */
    private fun signed(size: Long, segmentBytes: Int): ByteArray {
        val fields = mapOf(
            "model_id" to "tiny",
            "version" to 3,
            "size" to size,
            "chunk_bytes" to segmentBytes,
            "sha256" to ByteArray(32),
            "ciphertext_sha256" to ByteArray(32),
        )
        return cbor.writeValueAsBytes(listOf(ByteArray(0), emptyMap<String, Any>(), cbor.writeValueAsBytes(fields), ByteArray(64)))
    }

    @Test
    fun readsFieldsAndSegmentLayout() {
        val manifest = Manifest(signed(size = 100, segmentBytes = 40))
        assertEquals("tiny", manifest.modelId)
        assertEquals(3L, manifest.version)
        assertEquals(3L, manifest.segmentCount)
        assertEquals(100L + 3 * 16, manifest.ciphertextSize)
        assertEquals(56L, manifest.segmentOffset(1))
        assertEquals(56, manifest.segmentLength(0))
        assertEquals(36, manifest.segmentLength(2))
    }

    @Test(expected = IllegalArgumentException::class)
    fun rejectsAnEmptyModel() {
        Manifest(signed(size = 0, segmentBytes = 40))
    }
}
