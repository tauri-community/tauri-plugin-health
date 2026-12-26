package app.tauri.health

import org.junit.Assert.assertEquals
import org.junit.Test

class OneAtATimeTest {
    private val opened = mutableListOf<String>()
    private val screens = OneAtATime<String> { screen ->
        opened.add(screen)
        screen != "broken"
    }

    @Test
    fun `a second screen waits for the first`() {
        screens.show("a")
        screens.show("b")
        screens.show("c")
        assertEquals(listOf("a"), opened)
        screens.closed()
        assertEquals(listOf("a", "b"), opened)
        screens.closed()
        screens.closed()
        assertEquals(listOf("a", "b", "c"), opened)
        screens.show("d")
        assertEquals("d", opened.last())
    }

    @Test
    fun `a screen that cannot open does not hold up the next`() {
        screens.show("a")
        screens.show("broken")
        screens.show("b")
        screens.closed()
        assertEquals(listOf("a", "broken", "b"), opened)
        assertEquals(listOf("b"), screens.clear())
    }

    @Test
    fun `clearing returns the screens without an answer`() {
        screens.show("a")
        screens.show("b")
        assertEquals(listOf("a", "b"), screens.clear())
        assertEquals(emptyList<String>(), screens.clear())
        screens.show("c")
        assertEquals(listOf("a", "c"), opened)
    }
}
