package org.quitlock.core

import dev.t342.tracemark.captureLogs
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What a computer is told of the apps on the phone (docs/src/protocol/sessions.md, "The apps"). */
class AppsReplyTest {
    private val firefox = InstalledApp(
        "org.mozilla.firefox", "Firefox", "Play Store", browser = true,
        why = AppRules.Reason.BROWSER, needs = setOf(AppList.BROWSERS), blockable = true,
    )
    private val plain = InstalledApp("com.example.notes", null, "Unknown source", browser = false, why = null, needs = emptySet(), blockable = false)

    private fun text(json: Json) = String(CanonicalJson.encode(json), Charsets.UTF_8)

    @Test
    fun eachAppSaysWhatChooseAppsNeeds() {
        // desktop/core/src/apps.rs reads this same text in its tests.
        assertEquals(
            """{"apps":[{"blockable":false,"browser":false,"package":"com.example.notes","source":"Unknown source"},""" +
                """{"blockable":true,"browser":true,"needs":["browser_allowlist"],"package":"org.mozilla.firefox","source":"Play Store","title":"Firefox","why":"browser"}]}""",
            text(AppsReply.apps(listOf(firefox, plain))),
        )
    }

    @Test
    fun theLongestAnswersFitInOneFrame() {
        val long = "\"".repeat(AppChoices.MAX_TITLE)
        val apps = (0 until AppsReply.MAX_APPS + 50).map {
            InstalledApp("a".repeat(217) + "%06d".format(it), long, long, true, AppRules.Reason.STANDARD_BLOCKLIST.takeIf { _ -> it >= 50 }, AppList.entries.toSet(), false)
        }
        val answer = AppsReply.apps(apps)
        assertTrue(CanonicalJson.encode(answer).size <= Frame.MAX_BODY)
        val sent = (answer["apps"] as Json.Arr).items.map { ((it as Json.Obj)["package"] as Json.Str).value }
        assertEquals(apps.drop(50).map { it.packageName }, sent, "those kept from running are never the ones left out")

        val icons = (0 until AppsReply.MAX_ICONS).associate { "b".repeat(222) + it to ByteArray(AppsReply.MAX_ICON_BYTES) }
        assertTrue(CanonicalJson.encode(AppsReply.icons(icons)).size <= Frame.MAX_BODY)
    }

    @Test
    fun anIconThatIsTooLargeIsLeftOut() {
        val icons = AppsReply.icons(mapOf("com.a" to byteArrayOf(1, 2), "com.b" to ByteArray(AppsReply.MAX_ICON_BYTES + 1)))
        assertEquals("""{"icons":[{"package":"com.a","png":"0102"}]}""", text(icons))
    }

    @Test
    fun anImproperRequestIsNotAnswered() {
        fun asked(body: String) = AppsReply.iconsAsked(CanonicalJson.parse(body.toByteArray()) as Json.Obj)
        assertEquals(listOf("com.a", "com.b"), asked("""{"op":"app_icons","packages":["com.a","com.b"]}"""))
        assertNull(asked("""{"op":"app_icons"}"""))
        assertNull(asked("""{"op":"app_icons","packages":[1]}"""))
        val many = List(AppsReply.MAX_ICONS + 1) { "\"a$it\"" }.joinToString(",")
        assertNull(asked("""{"op":"app_icons","packages":[$many]}"""))
    }

    @Test
    fun theLogHoldsNoneOfIt() {
        val backend = object : SessionBackend {
            override fun hello() = Json.Obj(emptyMap())
            override fun request(op: String, request: Json.Obj) = when (op) {
                "apps" -> AppsReply.apps(listOf(firefox, plain))
                "app_icons" -> AppsReply.iconsAsked(request)?.let { names -> AppsReply.icons(names.associateWith { byteArrayOf(7) }) }
                else -> null
            }
            override fun bundle(bytes: ByteArray, apk: ByteArray?) = error("no bundle is sent")
        }
        val sent = ByteArrayOutputStream()
        Frame.write(sent, FrameType.REQUEST, """{"op":"apps"}""".toByteArray())
        Frame.write(sent, FrameType.REQUEST, """{"op":"app_icons","packages":["org.mozilla.firefox"]}""".toByteArray())
        Frame.write(sent, FrameType.BYE, ByteArray(0))
        val logs = captureLogs { assertEquals(SessionEnd.BYE, SessionServer(backend).serve(ByteArrayInputStream(sent.toByteArray()), ByteArrayOutputStream())) }
        val written = logs.joinToString("\n") { r -> "${r.message} ${r.fields} ${r.spans.map { it.fields }}" }
        assertTrue("app_icons" in written, "the requests themselves are in the log: $written")
        for (word in listOf("firefox", "Firefox", "example", "Play Store")) assertFalse(word in written, "'$word' is in the log: $written")
    }
}
