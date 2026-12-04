// The demo's only screen: start the VM with the model, then chat with it.
package io.github.enclaveml.pvmapp

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Typeface
import android.os.Bundle
import android.text.InputType
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.ScrollView
import android.widget.TextView
import io.github.enclaveml.pvm.PrivateModel
import io.github.enclaveml.pvm.PrivateModel.Status
import io.github.enclaveml.pvm.PrivateModelConfig
import io.github.enclaveml.pvm.Sampling
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

class MainActivity : Activity() {
    private val scope = MainScope()
    private lateinit var model: PrivateModel
    private lateinit var chat: ChatView

    private lateinit var statusText: TextView
    private lateinit var logText: TextView
    private lateinit var promptField: EditText
    private lateinit var menuButton: Button
    private lateinit var startStopButton: Button
    private lateinit var sendButton: Button

    /** An operation is running; buttons stay disabled until it ends. */
    private var busy = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        model = PrivateModel(
            this,
            PrivateModelConfig(
                serverUrl = BuildConfig.SERVER_URL,
                serverCaAsset = "server_ca.crt",
                debug = BuildConfig.VM_DEBUG,
                log = { line -> runOnUiThread { appendLog(line) } },
            ),
        )
        setContentView(layout())
        scope.launch { model.status.collect { render(it) } }
    }

    override fun onDestroy() {
        scope.cancel()
        model.close()
        super.onDestroy()
    }

    private fun layout(): View {
        statusText = TextView(this).apply { textSize = 16f }
        startStopButton = button("Start") { startOrStop() }
        menuButton = button("⋮") { showMenu() }

        chat = ChatView(this)
        chat.add(fromUser = false, "Tap Start, then ask me something.")
        logText = TextView(this).apply {
            textSize = 12f
            typeface = Typeface.MONOSPACE
            setTextIsSelectable(true)
        }
        val pages = listOf(ScrollView(this).apply { addView(chat.container) }, ScrollView(this).apply { addView(logText) })
        val pager = FrameLayout(this).apply { pages.forEach { addView(it) } }
        val tabs = listOf("Chat", "Log").mapIndexed { index, name -> button(name) { showPage(pages, index) } }
        showPage(pages, 0)

        promptField = EditText(this).apply {
            hint = "Ask the model"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            maxLines = 4
        }
        sendButton = button("Send") { send() }

        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setOnApplyWindowInsetsListener { view, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                view.setPadding(32, 32 + bars.top, 32, 32 + bars.bottom)
                insets
            }
            val title = TextView(context).apply { text = "Private model"; textSize = 24f }
            addView(row(title, menuButton, weights = listOf(1f, 0f)))
            addView(statusText)
            addView(startStopButton)
            addView(row(*tabs.toTypedArray()))
            addView(pager, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(row(promptField, sendButton, weights = listOf(1f, 0f)))
        }
    }

    private fun render(status: Status) {
        statusText.text = when (status) {
            Status.Stopped -> "VM stopped"
            Status.Starting -> "Starting the VM"
            is Status.Downloading -> "Downloading: ${status.bytes / MIB} of ${status.total / MIB} MiB"
            Status.Attesting -> "Attesting the VM"
            is Status.Delivering -> "Delivering to the VM: segment ${status.segment} of ${status.total}"
            is Status.Ready -> "Ready: ${status.modelId} version ${status.version}"
            is Status.Failed -> "Failed: ${status.message}"
        }
        // After a failure, Start tries again; it reuses the VM if it is still running.
        startStopButton.text = if (canStart(status)) "Start" else "Stop"
        startStopButton.isEnabled = !busy
        menuButton.isEnabled = !busy
        sendButton.isEnabled = !busy && status is Status.Ready
    }

    private fun canStart(status: Status) = status is Status.Stopped || status is Status.Failed

    private fun startOrStop() {
        if (canStart(model.status.value)) {
            launchOperation("Start") { model.ensureLoaded() }
        } else {
            launchOperation("Stop") { model.stop() }
        }
    }

    /** The less common actions: get a newer model, or start over. */
    private fun showMenu() {
        PopupMenu(this, menuButton).apply {
            menu.add("Update model").setOnMenuItemClickListener {
                launchOperation("Update") { model.update() }
                true
            }
            menu.add("Reset").setOnMenuItemClickListener {
                confirmReset()
                true
            }
            show()
        }
    }

    /** Runs one model operation, keeping the buttons disabled until it ends. */
    private fun launchOperation(name: String, block: suspend () -> Unit) {
        busy = true
        render(model.status.value)
        scope.launch {
            try {
                block()
            } catch (e: Exception) {
                appendLog("$name failed: ${e.message}")
            } finally {
                busy = false
                render(model.status.value)
            }
        }
    }

    private fun send() {
        val prompt = promptField.text.toString().trim()
        if (prompt.isEmpty()) return
        promptField.text.clear()
        chat.add(fromUser = true, prompt)
        val answer = chat.add(fromUser = false, "…")
        val started = System.currentTimeMillis()
        val text = StringBuilder()
        launchOperation("Generate") {
            try {
                model.generate(chatMl(prompt), sampling = SAMPLING).collect { piece ->
                    text.append(piece)
                    answer.text = text
                    chat.scrollToEnd()
                }
            } finally {
                val seconds = (System.currentTimeMillis() - started) / 1000.0
                answer.text = "${text.ifEmpty { "(no answer)" }}\n%.1f s".format(Locale.US, seconds)
            }
        }
    }

    private fun confirmReset() {
        AlertDialog.Builder(this)
            .setTitle("Reset?")
            .setMessage("Deletes the VM, the model stored in it and the downloaded encrypted model.")
            .setPositiveButton("Reset") { _, _ -> launchOperation("Reset") { model.reset() } }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun appendLog(line: String) {
        val time = SimpleDateFormat("HH:mm:ss", Locale.US).format(Date())
        logText.append("$time  $line\n")
    }

    private fun showPage(pages: List<View>, index: Int) {
        pages.forEachIndexed { i, page -> page.visibility = if (i == index) View.VISIBLE else View.GONE }
    }

    private fun button(label: String, onClick: () -> Unit) = Button(this).apply {
        text = label
        setOnClickListener { onClick() }
    }

    private fun row(vararg views: View, weights: List<Float> = views.map { 1f }) = LinearLayout(this).apply {
        views.zip(weights).forEach { (view, weight) ->
            addView(view, LinearLayout.LayoutParams(if (weight > 0) 0 else WRAP_CONTENT, WRAP_CONTENT, weight))
        }
    }

    private companion object {
        const val MIB = 1024 * 1024

        const val SYSTEM_PROMPT =
            "You are a helpful assistant running privately on the user's Android phone, inside a " +
                "protected virtual machine (pVM) isolated by pKVM, Android's protected hypervisor. " +
                "Android and the apps cannot read your memory, and the user's messages never leave " +
                "the phone. Your model was delivered encrypted and released only after this VM's " +
                "attestation was verified. Answer clearly and concisely. If you are not sure, say so."

        /**
         * Qwen3's chat template (ChatML). The empty thinking block makes it answer directly.
         * Change it to match your model.
         */
        fun chatMl(prompt: String) =
            "<|im_start|>system\n$SYSTEM_PROMPT<|im_end|>\n" +
                "<|im_start|>user\n$prompt<|im_end|>\n" +
                "<|im_start|>assistant\n<think>\n\n</think>\n\n"

        /** Qwen3's recommended sampling without thinking. Change it to match your model. */
        val SAMPLING = Sampling(temperature = 0.7f, topK = 20, topP = 0.8f)
    }
}
