package org.quitlock.core

import dev.t342.tracemark.Level
import dev.t342.tracemark.assertLogged
import dev.t342.tracemark.captureLogs
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** The phone ends a connection itself, always with a BYE that says why. */
class SessionServerTest {
    private class Backend(var refusing: String? = null, val failing: Boolean = false) : SessionBackend {
        override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(2)))
        override fun refusal() = refusing
        override fun request(op: String, request: Json.Obj): Json.Obj? {
            if (failing) throw IllegalStateException("boom")
            return Json.Obj(mapOf("op" to Json.Str(op)))
        }
        override fun bundle(bytes: ByteArray, apk: ByteArray?) = BundleResult(ResultCode.MALFORMED)
    }

    private fun computer(vararg frames: Pair<FrameType, ByteArray>): ByteArrayInputStream {
        val out = ByteArrayOutputStream()
        for ((type, body) in frames) Frame.write(out, type, body)
        return ByteArrayInputStream(out.toByteArray())
    }

    private fun request(op: String) = FrameType.REQUEST to CanonicalJson.encode(Json.Obj(mapOf("op" to Json.Str(op))))

    private fun frames(bytes: ByteArray): List<Frame> {
        val input = ByteArrayInputStream(bytes)
        return generateSequence { Frame.read(input) }.toList()
    }

    private fun reason(frame: Frame): String {
        assertEquals(FrameType.BYE, frame.type)
        return ((CanonicalJson.parse(frame.body) as Json.Obj)["reason"] as Json.Str).value
    }

    @Test
    fun aRefusalComesInsteadOfTheHello() {
        val out = ByteArrayOutputStream()
        val end = SessionServer(Backend(refusing = "locked")).serve(computer(request("status")), out)
        assertEquals(SessionEnd.REFUSED, end)
        val sent = frames(out.toByteArray())
        assertEquals(1, sent.size)
        assertEquals("locked", reason(sent[0]))
    }

    @Test
    fun aRefusalMidwayEndsTheConnectionBeforeAnswering() {
        // Asked before the hello, then before each frame: the phone locks after the first answer.
        var asked = 0
        val backend = object : SessionBackend by Backend() {
            override fun refusal() = if (++asked >= 3) "locked" else null
        }
        val out = ByteArrayOutputStream()
        val end = SessionServer(backend).serve(computer(request("status"), request("config")), out)
        assertEquals(SessionEnd.REFUSED, end)
        val sent = frames(out.toByteArray())
        assertEquals(listOf(FrameType.HELLO, FrameType.RESPONSE, FrameType.BYE), sent.map { it.type })
        assertEquals("locked", reason(sent.last()))
    }

    @Test
    fun aFaultOnThePhoneIsReportedNotSwallowed() {
        val out = ByteArrayOutputStream()
        val end = SessionServer(Backend(failing = true)).serve(computer(request("status")), out)
        assertEquals(SessionEnd.REFUSED, end)
        val sent = frames(out.toByteArray())
        assertEquals(listOf(FrameType.HELLO, FrameType.BYE), sent.map { it.type })
        assertEquals("error", reason(sent[1]))
    }

    @Test
    fun theComputersByeIsNotAnswered() {
        val out = ByteArrayOutputStream()
        val end = SessionServer(Backend()).serve(computer(request("status"), FrameType.BYE to ByteArray(0)), out)
        assertEquals(SessionEnd.BYE, end)
        val sent = frames(out.toByteArray())
        assertEquals(listOf(FrameType.HELLO, FrameType.RESPONSE), sent.map { it.type })
        assertNull(sent.firstOrNull { it.type == FrameType.BYE })
    }

    @Test
    fun aPhoneSideFaultIsInTheDeveloperLogWithItsCause() {
        val records = captureLogs { SessionServer(Backend(failing = true)).serve(computer(request("status")), ByteArrayOutputStream()) }
        // The request is a span, closed even though it threw.
        val request = records.first { r -> r.message == "close" && r.spans.any { it.name == "request" } }
        assertEquals("status", request.spans.single { it.name == "request" }.fields.toMap()["op"])
        val fault = records.assertLogged(Level.Error, "fault on the phone's side")
        assertEquals("boom", fault.cause?.message)
    }
}
