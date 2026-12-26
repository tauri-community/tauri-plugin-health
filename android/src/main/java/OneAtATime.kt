// Android shows one permission screen at a time. It answers a second request
// right away, as if the user had refused, and Tauri then hands both answers
// to the second call.

package app.tauri.health

/**
 * Opens screens one after the other. [open] returns false when a screen could
 * not be opened, and the next one gets its turn.
 */
class OneAtATime<T : Any>(private val open: (T) -> Boolean) {
    private val waiting = ArrayDeque<T>()
    private var shown: T? = null

    fun show(screen: T) {
        waiting.addLast(screen)
        next()
    }

    /** Call this when the user is done with the screen. */
    fun closed() {
        shown = null
        next()
    }

    /** Forgets every screen, and returns those that got no answer. */
    fun clear(): List<T> {
        val unanswered = listOfNotNull(shown) + waiting
        shown = null
        waiting.clear()
        return unanswered
    }

    private fun next() {
        while (shown == null) {
            val screen = waiting.removeFirstOrNull() ?: return
            shown = screen
            if (!open(screen)) shown = null
        }
    }
}
