package app.tauri.health

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PermissionsWireTest {
    @Test
    fun `a plain read request has no extras`() {
        val request = WireJson.parse<PermissionsRequest>("""{"read":["steps"]}""")
        assertEquals(listOf(Metric.Steps), request.read)
        assertNull(request.write)
        assertNull(request.history)
        assertNull(request.background)
    }

    @Test
    fun `extras are parsed and reported`() {
        val request = WireJson.parse<PermissionsRequest>(
            """{"read":[],"write":["sleep"],"history":true,"background":true}""",
        )
        assertEquals(listOf(Metric.Sleep), request.write)
        assertEquals(true, request.history)
        val json = WireJson.stringify(
            PermissionsResponse(
                granted = emptyList(), state = PermissionAccuracy.Exact,
                write = listOf(Metric.Sleep), history = true, background = false,
            ),
        )
        assertEquals(
            WireJson.mapper.readTree(
                """{"granted":[],"state":"exact","write":["sleep"],
                   "history":true,"background":false}""",
            ),
            WireJson.mapper.readTree(json),
        )
    }

    @Test
    fun `watch options and events match the wire`() {
        val options = WireJson.parse<WatchOptions>("""{"metrics":["steps","sleep"]}""")
        assertEquals(listOf(Metric.Steps, Metric.Sleep), options.metrics)
        assertEquals(
            """{"metrics":["heartRate"]}""",
            WireJson.stringify(HealthDataChanged(listOf(Metric.HeartRate))),
        )
    }
}
