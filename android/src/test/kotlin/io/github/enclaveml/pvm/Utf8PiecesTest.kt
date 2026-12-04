// Tests for joining text pieces that split UTF-8 characters.
package io.github.enclaveml.pvm

import org.junit.Assert.assertEquals
import org.junit.Test

class Utf8PiecesTest {
    @Test
    fun joinsCharactersSplitAcrossPieces() {
        val bytes = "año 😀 ok".toByteArray()
        val pieces = Utf8Pieces()
        val text = bytes.map { pieces.decode(byteArrayOf(it)) }.joinToString("") + pieces.finish()
        assertEquals("año 😀 ok", text)
    }

    @Test
    fun holdsBackOnlyIncompleteCharacters() {
        val pieces = Utf8Pieces()
        val smile = "😀".toByteArray()
        assertEquals("a", pieces.decode("a".toByteArray() + smile.copyOfRange(0, 2)))
        assertEquals("😀b", pieces.decode(smile.copyOfRange(2, 4) + "b".toByteArray()))
        assertEquals("", pieces.finish())
    }

    @Test
    fun replacesATruncatedCharacterAtTheEnd() {
        val pieces = Utf8Pieces()
        assertEquals("", pieces.decode("é".toByteArray().copyOfRange(0, 1)))
        assertEquals("�", pieces.finish())
    }
}
