// HTTPS client for the model delivery server. API: docs/server-api.md.
package io.github.enclaveml.pvm

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.KeyStore
import java.security.cert.CertificateFactory
import java.util.Base64
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManagerFactory

/** The server answered with an unexpected HTTP status. */
class ServerException(val status: Int, message: String) : IOException(message)

internal class DeliveryServer(context: Context, private val config: PrivateModelConfig) {
    /** One attestation attempt: a session id and the nonce N to attest. */
    data class Session(val id: String, val nonce: ByteArray)

    private val sslContext: SSLContext? = config.serverCaAsset?.let { pinnedContext(context, it) }

    fun manifest(): Manifest = Manifest(send("GET", "/manifest") { it.readNBytes(MAX_RESPONSE_BYTES) })

    fun openSession(manifest: Manifest): Session {
        val body = JSONObject().put("model_id", manifest.modelId).put("version", manifest.version)
        val reply = JSONObject(sendJson("/challenge", body))
        return Session(reply.getString("session_id"), decode(reply.getString("nonce")))
    }

    /** Posts the evidence. Returns the signed key release if the server accepts it. */
    fun attest(session: Session, evidence: PayloadClient.Evidence): ByteArray {
        val certificates = JSONArray(evidence.certificates.map { encode(it) })
        val body = JSONObject()
            .put("session_id", session.id)
            .put("evidence", JSONObject().put("format", "avf-x509").put("certificates", certificates))
            .put("ephemeral_public_key", encode(evidence.publicKey))
        return decode(JSONObject(sendJson("/attest", body)).getString("release"))
    }

    /** Streams the ciphertext to [consume], starting at byte [offset]. */
    fun <T> download(offset: Long, consume: (InputStream) -> T): T =
        send("GET", "/model", range = offset.takeIf { it > 0 }, consume = consume)

    private fun sendJson(path: String, body: JSONObject): String =
        send("POST", path, body.toString().toByteArray()) { String(it.readNBytes(MAX_RESPONSE_BYTES)) }

    private fun <T> send(
        method: String,
        path: String,
        body: ByteArray? = null,
        range: Long? = null,
        consume: (InputStream) -> T,
    ): T {
        val connection = URL(config.serverUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
        if (connection is HttpsURLConnection && sslContext != null) {
            connection.sslSocketFactory = sslContext.socketFactory
        }
        try {
            connection.requestMethod = method
            connection.connectTimeout = TIMEOUT_MS
            connection.readTimeout = TIMEOUT_MS
            range?.let { connection.setRequestProperty("Range", "bytes=$it-") }
            if (body != null) {
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use { it.write(body) }
            }
            val status = connection.responseCode
            val expected = if (range != null) HTTP_PARTIAL_CONTENT else HttpURLConnection.HTTP_OK
            if (status != expected) {
                val detail = connection.errorStream?.use { String(it.readNBytes(1024)) }.orEmpty()
                throw ServerException(status, "$method $path returned HTTP $status $detail".trim())
            }
            return connection.inputStream.use(consume)
        } finally {
            connection.disconnect()
        }
    }

    private companion object {
        const val TIMEOUT_MS = 15_000
        const val MAX_RESPONSE_BYTES = 64 * 1024
        const val HTTP_PARTIAL_CONTENT = 206

        fun encode(bytes: ByteArray): String = Base64.getEncoder().encodeToString(bytes)

        fun decode(text: String): ByteArray = Base64.getDecoder().decode(text)

        /** TLS that trusts only the CA certificate in [asset]. */
        fun pinnedContext(context: Context, asset: String): SSLContext {
            val ca = context.assets.open(asset).use { CertificateFactory.getInstance("X.509").generateCertificate(it) }
            val keyStore = KeyStore.getInstance(KeyStore.getDefaultType()).apply {
                load(null, null)
                setCertificateEntry("server-ca", ca)
            }
            val trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(keyStore) }
            return SSLContext.getInstance("TLS").apply { init(null, trust.trustManagers, null) }
        }
    }
}
