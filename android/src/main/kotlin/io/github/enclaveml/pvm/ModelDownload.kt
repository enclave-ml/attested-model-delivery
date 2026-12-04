// The encrypted model and its manifest, downloaded into app storage. Both are public.
package io.github.enclaveml.pvm

import java.io.File
import java.io.FileOutputStream
import java.io.RandomAccessFile
import java.security.MessageDigest

internal class ModelDownload(private val directory: File) {
    private val manifestFile = File(directory, "manifest.cose")
    private val ciphertextFile = File(directory, "model.enc")
    private val partialFile = File(directory, "model.enc.part")

    /** The manifest of the completely downloaded model, if there is one. */
    fun current(): Manifest? {
        if (!manifestFile.isFile || !ciphertextFile.isFile) return null
        return runCatching { Manifest(manifestFile.readBytes()) }.getOrNull()
            ?.takeIf { ciphertextFile.length() == it.ciphertextSize }
    }

    /** Downloads the model [manifest] describes, resuming an interrupted download. */
    fun download(server: DeliveryServer, manifest: Manifest, onProgress: (bytes: Long, total: Long) -> Unit) {
        if (current()?.signed?.contentEquals(manifest.signed) == true) return
        directory.mkdirs()
        // A new manifest makes any earlier download useless.
        if (!manifestFile.isFile || !manifestFile.readBytes().contentEquals(manifest.signed)) {
            ciphertextFile.delete()
            partialFile.delete()
            manifestFile.writeBytes(manifest.signed)
        }

        val total = manifest.ciphertextSize
        var written = partialFile.length()
        if (written < total) server.download(written) { input ->
            FileOutputStream(partialFile, true).use { output ->
                val buffer = ByteArray(BUFFER_BYTES)
                while (written < total) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    output.write(buffer, 0, count)
                    written += count
                    onProgress(written, total)
                }
            }
        }

        check(partialFile.length() == total) { "Download incomplete: ${partialFile.length()} of $total bytes" }
        if (!sha256(partialFile).contentEquals(manifest.ciphertextSha256)) {
            partialFile.delete()
            error("The downloaded model does not match its manifest; deleted it")
        }
        check(partialFile.renameTo(ciphertextFile)) { "Cannot move the downloaded model into place" }
    }

    /** Opens the downloaded ciphertext to read its segments. */
    fun segments(manifest: Manifest) = Segments(RandomAccessFile(ciphertextFile, "r"), manifest)

    /** The encrypted segments of a downloaded model, read by index. */
    class Segments(private val file: RandomAccessFile, private val manifest: Manifest) : AutoCloseable {
        fun read(index: Long): ByteArray {
            file.seek(manifest.segmentOffset(index))
            return ByteArray(manifest.segmentLength(index)).also { file.readFully(it) }
        }

        override fun close() = file.close()
    }

    fun delete() {
        directory.deleteRecursively()
    }

    private fun sha256(file: File): ByteArray {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buffer = ByteArray(BUFFER_BYTES)
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                digest.update(buffer, 0, count)
            }
        }
        return digest.digest()
    }

    private companion object {
        const val BUFFER_BYTES = 1024 * 1024
    }
}
