package org.quitlock.core

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json as KxJson

/**
 * The classifier decides whether a change applies at once or waits out the
 * delay, so a mistake here is a bypass. The cases are shared with the CLI
 * (protocol/vectors/classifier.json); each states its answer by hand.
 */
class ConfigTest {
    private val root = KxJson.parseToJsonElement(
        File(checkNotNull(System.getProperty("quitlock.vectors")), "classifier.json").readText()
    ).jsonObject

    private fun convert(element: JsonElement): Json = when (element) {
        is JsonObject -> Json.Obj(element.mapValues { convert(it.value) })
        is JsonArray -> Json.Arr(element.map(::convert))
        is JsonPrimitive -> when {
            element.isString -> Json.Str(element.content)
            element.content == "true" || element.content == "false" -> Json.Bool(element.boolean)
            else -> Json.Num(element.long)
        }
    }

    private fun obj(element: JsonElement) = convert(element) as Json.Obj

    @Test
    fun classifierAgreesWithEverySharedCase() {
        val cases = root.getValue("changes").jsonArray.map { it.jsonObject }
        assertTrue(cases.size >= 40)
        val wrong = cases.mapNotNull { case ->
            val name = case.getValue("name").jsonPrimitive.content
            val expected = case.getValue("expect").jsonPrimitive.content == "tightening"
            val got = ConfigRulesV1.isTightening(obj(case.getValue("current")), obj(case.getValue("proposed")))
            if (got == expected) null else "$name: expected ${if (expected) "tightening" else "loosening"}"
        }
        assertEquals(emptyList(), wrong)
    }

    /** What the phone shows must agree with what it decides: tightening exactly when every change is. */
    @Test
    fun theDiffShownOnThePhoneAgreesWithTheClassifier() {
        val wrong = root.getValue("changes").jsonArray.map { it.jsonObject }.mapNotNull { case ->
            val name = case.getValue("name").jsonPrimitive.content
            val current = Config.parse(obj(case.getValue("current"))) ?: return@mapNotNull null
            val proposed = Config.parse(obj(case.getValue("proposed"))) ?: return@mapNotNull null
            val changes = ConfigDiff.of(current, proposed)
            val shown = changes.all { it.tightening }
            if (shown == Config.isTightening(current, proposed)) null else "$name: $changes"
        }
        assertEquals(emptyList(), wrong)
    }

    @Test
    fun validationAgreesWithEverySharedCase() {
        val cases = root.getValue("configs").jsonArray.map { it.jsonObject }
        assertTrue(cases.size >= 40)
        val wrong = cases.mapNotNull { case ->
            val name = case.getValue("name").jsonPrimitive.content
            val expected = case.getValue("valid").jsonPrimitive.boolean
            if (ConfigRulesV1.isValid(obj(case.getValue("config"))) == expected) null else "$name: expected valid=$expected"
        }
        assertEquals(emptyList(), wrong)
    }

    /** Every shared tightening case, reversed, must be loosening (unless nothing changed). */
    @Test
    fun reversingATighteningChangeIsLoosening() {
        for (case in root.getValue("changes").jsonArray.map { it.jsonObject }) {
            if (case.getValue("expect").jsonPrimitive.content != "tightening") continue
            val current = Config.parse(obj(case.getValue("current")))!!
            val proposed = Config.parse(obj(case.getValue("proposed")))!!
            if (current == proposed) continue
            assertFalse(Config.isTightening(proposed, current), case.getValue("name").jsonPrimitive.content)
        }
    }

    @Test
    fun anInvalidConfigOnEitherSideIsNeverTightening() {
        val valid = obj(root.getValue("configs").jsonArray.first().jsonObject.getValue("config"))
        val invalid = Json.Obj(mapOf("schema" to Json.Num(1)))
        assertFalse(ConfigRulesV1.isTightening(valid, invalid))
        assertFalse(ConfigRulesV1.isTightening(invalid, valid))
        assertFalse(ConfigRulesV1.isTightening(invalid, invalid))
    }

    @Test
    fun parsedFieldsAndTierDurations() {
        val config = assertNotNull(Config.parse(obj(root.getValue("configs").jsonArray.first().jsonObject.getValue("config"))))
        assertEquals("family-filter-dns.cleanbrowsing.org", config.dnsHost)
        assertEquals(DelayTier.MEDIUM, config.delayTier)
        assertEquals(InstallPolicy.TRUSTED_INSTALLERS, config.installPolicy)
        assertEquals(setOf("com.example.bad"), config.appBlocklist)
        assertFalse(config.hasUnknownKeys)

        val hour = 60L * 60 * 1000
        assertEquals(listOf(3 * hour, 12 * hour, 24 * hour, 72 * hour), DelayTier.entries.map { it.millis })
    }

    /** Older apps do not know chrome.safe_sites: it is written only when on, and reads back the same. */
    @Test
    fun safeSitesIsWrittenOnlyWhenOn() {
        val off = Config.DEFAULT.copy(safeSites = false)
        assertFalse((off.toJson()["chrome"] as Json.Obj).fields.containsKey("safe_sites"))
        val on = off.copy(safeSites = true)
        assertEquals(Json.Bool(true), (on.toJson()["chrome"] as Json.Obj)["safe_sites"])
        assertEquals(on, Config.parse(on.toJson()))
        assertEquals(off, Config.parse(off.toJson()))
    }

    /** Older apps do not know dns.fallback_host: it is written only when set, and reads back the same. */
    @Test
    fun fallbackIsWrittenOnlyWhenSet() {
        val none = Config.DEFAULT.copy(dnsFallback = null)
        assertFalse((none.toJson()["dns"] as Json.Obj).fields.containsKey("fallback_host"))
        assertEquals(none, Config.parse(none.toJson()))
        val set = none.copy(dnsFallback = "filter.example.net")
        assertEquals(Json.Str("filter.example.net"), (set.toJson()["dns"] as Json.Obj)["fallback_host"])
        assertEquals(set, Config.parse(set.toJson()))
    }

    /**
     * A stored config must always read back, so a fallback on the primary's
     * provider parses; only a config that arrives is refused for it.
     */
    @Test
    fun aSameProviderFallbackParsesButIsNotAccepted() {
        val json = Config.DEFAULT.copy(dnsHost = "family-filter-dns.cleanbrowsing.org", dnsFallback = "adult-filter-dns.cleanbrowsing.org").toJson()
        assertNotNull(Config.parse(json))
        assertFalse(ConfigRulesV1.isValid(json))
    }

    /** Released phones do not know connect.wifi: its section is written only when on. */
    @Test
    fun wifiIsWrittenOnlyWhenOn() {
        val off = Config.DEFAULT
        assertFalse(off.toJson().fields.containsKey("connect"))
        val on = off.copy(wifi = true)
        assertEquals(Json.Obj(mapOf("wifi" to Json.Bool(true))), on.toJson()["connect"])
        assertEquals(on, Config.parse(on.toJson()))
        assertEquals(off, Config.parse(off.toJson()))
    }

    /** The review a person approves shows the change, and turning Wi-Fi on as loosening. */
    @Test
    fun wifiShowsInTheReview() {
        val on = Config.DEFAULT.copy(wifi = true)
        assertEquals(listOf(ConfigChange(Setting.WIFI, ConfigChange.Op.SET, "on", tightening = false)), ConfigDiff.of(Config.DEFAULT, on))
        assertEquals(listOf(ConfigChange(Setting.WIFI, ConfigChange.Op.SET, "off", tightening = true)), ConfigDiff.of(on, Config.DEFAULT))
    }
}
