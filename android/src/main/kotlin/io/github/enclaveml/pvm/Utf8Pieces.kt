// Joins generated text pieces that may split a UTF-8 character.
package io.github.enclaveml.pvm

/** Decodes a stream of byte pieces, holding back an incomplete character until the next piece. */
internal class Utf8Pieces {
    private var pending = ByteArray(0)

    fun decode(piece: ByteArray): String {
        val bytes = pending + piece
        val end = completeLength(bytes)
        pending = bytes.copyOfRange(end, bytes.size)
        return bytes.decodeToString(0, end)
    }

    /** Whatever is left at the end, with an incomplete character replaced. */
    fun finish(): String = pending.decodeToString().also { pending = ByteArray(0) }

    /** Length of the longest prefix that does not end inside a character. */
    private fun completeLength(bytes: ByteArray): Int {
        for (back in 1..minOf(3, bytes.size)) {
            val byte = bytes[bytes.size - back].toInt() and 0xFF
            if (byte and 0xC0 == 0x80) continue // continuation byte
            val length = when {
                byte >= 0xF0 -> 4
                byte >= 0xE0 -> 3
                byte >= 0xC0 -> 2
                else -> 1
            }
            return if (length > back) bytes.size - back else bytes.size
        }
        return bytes.size
    }
}
