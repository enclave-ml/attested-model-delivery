// Chat bubbles for the user's prompts and the model's answers.
package io.github.enclaveml.pvmapp

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

class ChatView(private val context: Context) {
    val container = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(8), dp(12), dp(8), dp(20))
    }

    /** Adds a bubble and returns its text view, so an answer can grow as it streams in. */
    fun add(fromUser: Boolean, text: String): TextView {
        val bubble = TextView(context).apply {
            this.text = text
            textSize = 16f
            maxWidth = (context.resources.displayMetrics.widthPixels * 0.82f).toInt()
            setTextColor(if (fromUser) Color.WHITE else Color.rgb(35, 35, 35))
            setPadding(dp(16), dp(12), dp(16), dp(10))
            setTextIsSelectable(true)
            background = GradientDrawable().apply {
                setColor(if (fromUser) Color.rgb(48, 93, 160) else Color.rgb(224, 242, 231))
                cornerRadius = dp(18).toFloat()
            }
        }
        container.addView(LinearLayout(context).apply {
            gravity = if (fromUser) Gravity.END else Gravity.START
            setPadding(dp(8), dp(5), dp(8), dp(5))
            addView(bubble)
        })
        scrollToEnd()
        return bubble
    }

    // Not fullScroll: it also moves focus to the last bubble, away from the message field.
    fun scrollToEnd() {
        (container.parent as? ScrollView)?.let { scroll -> scroll.post { scroll.smoothScrollTo(0, container.height) } }
    }

    private fun dp(value: Int): Int = (value * context.resources.displayMetrics.density).toInt()
}
