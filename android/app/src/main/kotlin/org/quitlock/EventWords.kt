package org.quitlock

import android.content.Context
import org.quitlock.core.Rule
import org.quitlock.core.Json
import org.quitlock.core.PendingKind

/** History entries and countdowns in words, for the screens that show them. */
class EventWords(private val host: QuitLockActivity) {
    private fun getString(id: Int, vararg args: Any): String = host.getString(id, *args)
    private fun duration(ms: Long) = host.duration(ms)
    private fun why(code: String) = host.why(code)

    private fun closeReason(reason: String) = getString(
        when (reason) {
            "time_limit" -> R.string.ev_close_time_limit
            "computer_finished" -> R.string.ev_close_finished
            "connection_lost" -> R.string.ev_close_lost
            "tamper" -> R.string.ev_close_tamper
            "app_stopped" -> R.string.ev_close_app_stopped
            "error" -> R.string.ev_close_error
            else -> R.string.ev_close_here
        }
    )

    private val tamperWords = mapOf(
        "proxy" to R.string.tamper_proxy,
        "private_dns" to R.string.tamper_private_dns,
        "restrictions" to R.string.tamper_restrictions,
        "auto_time" to R.string.tamper_auto_time,
        "uninstall_block" to R.string.tamper_uninstall_block,
        "wireless_debugging" to R.string.tamper_wireless_debugging,
        "background_restricted" to R.string.tamper_background_restricted,
        "battery_optimized" to R.string.tamper_battery_optimized,
        "job_cancelled" to R.string.tamper_job_cancelled,
        "app_unsuspended" to R.string.tamper_app_unsuspended,
        "adb_install" to R.string.tamper_adb_install,
    )

    fun describe(entry: Json.Obj): String {
        val data = entry["data"] as? Json.Obj ?: Json.Obj(emptyMap())
        fun str(key: String) = (data[key] as? Json.Str)?.value.orEmpty()
        fun kind() = PendingKind.of(str("kind"))?.let { describe(it, Json.Obj(emptyMap())) } ?: str("kind")
        return when ((entry["kind"] as? Json.Str)?.value) {
            "arm" -> getString(R.string.ev_arm)
            "disarm" -> getString(
                when (str("how")) {
                    "exit" -> R.string.ev_disarm_exit
                    "dev_disarm" -> R.string.ev_disarm_dev_keep
                    else -> R.string.ev_disarm_dev
                }
            )
            "tester_mode" -> getString(if (str("step") == "on") R.string.ev_tester_mode_on else R.string.ev_tester_mode_off)
            "teardown" -> getString(R.string.ev_teardown)
            "teardown_failed" -> getString(R.string.ev_teardown_failed)
            "removal_abandoned" -> getString(R.string.ev_removal_abandoned)
            "upkeep_error" -> getString(R.string.ev_upkeep_error)
            "dns_migration" -> getString(R.string.ev_dns_migration, str("to"), str("fallback"))
            "dns_fallback" -> getString(
                when {
                    str("step") == "on" -> R.string.ev_dns_fallback_on
                    str("why") == "fallback_no_help" -> R.string.ev_dns_fallback_off_no_help
                    else -> R.string.ev_dns_fallback_off
                },
                str("host"),
            )
            "state" -> getString(if (str("step") == "restored") R.string.ev_state_restored else R.string.ev_state_damaged)
            "session_open" -> getString(if ((data["adb"] as? Json.Bool)?.value == true) R.string.ev_session_open_adb else R.string.ev_session_open)
            // Written by versions before 0.2, which had sessions.
            "session_close" -> getString(R.string.ev_session_close, closeReason(str("reason")))
            "debug_window_open" -> getString(R.string.ev_debug_open)
            "debug_window_close" -> getString(R.string.ev_debug_close, closeReason(str("reason")))
            "tamper" -> {
                val what = (data["what"] as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }
                val words = what.map { code -> tamperWords[code]?.let { getString(it) } ?: code }
                val pkg = str("package").ifEmpty { null }
                getString(R.string.ev_tamper, words.joinToString("; ") + (pkg?.let { " ($it)" } ?: ""))
            }
            "bundle" -> {
                val type = getString(
                    when (str("type")) {
                        "config" -> R.string.ev_type_config
                        "enrol" -> R.string.ev_type_enrol
                        "update" -> R.string.ev_type_update
                        "key_add" -> R.string.ev_type_key_add
                        "key_remove" -> R.string.ev_type_key_remove
                        "partner_remove" -> R.string.ev_type_partner_remove
                        "phone_secret" -> R.string.ev_type_phone_secret
                        "exit" -> R.string.ev_type_exit
                        "rule" -> R.string.ev_type_rule
                        else -> R.string.ev_type_other
                    }
                )
                when {
                    str("code") != "ok" -> getString(R.string.ev_bundle_refused, type, why(str("code")))
                    str("effect") == "delayed" -> getString(R.string.ev_bundle_delayed, type)
                    str("effect") == "waiting" -> getString(R.string.ev_bundle_waiting, type)
                    data["at_once"] == Json.Bool(true) -> getString(R.string.ev_bundle_at_once, type)
                    else -> getString(R.string.ev_bundle_applied, type)
                }
            }
            "pending_start" -> getString(R.string.ev_pending_start, kind(), duration((data["delay_ms"] as? Json.Num)?.value ?: 0))
            "pending_cancel" -> getString(R.string.ev_pending_cancel, kind())
            "pending_done" -> getString(R.string.ev_pending_done, kind())
            "config" -> getString(R.string.ev_config)
            "keys" -> getString(
                when (str("reason")) {
                    "enrolment" -> R.string.ev_keys_enrolment
                    "re_pair" -> R.string.ev_keys_re_pair
                    "partner_remove" -> R.string.ev_keys_partner_removed
                    else -> R.string.ev_keys_changed
                }
            )
            "re_pair" -> getString(if (str("step") == "cancelled") R.string.ev_re_pair_cancelled else R.string.ev_re_pair_ready)
            "rule" -> {
                val rule = Rule.parse(data["rule"])
                if (rule == null) getString(R.string.ev_rule_changed, "?")
                else getString(R.string.ev_rule_changed, "${rule.delayed} / ${if (rule.atOnce == 0) "–" else rule.atOnce} / ${if (rule.tighten == 0) "–" else rule.tighten}")
            }
            "waiting" -> {
                val role = getString(if (str("role") == "partner") R.string.role_partner else R.string.role_owner)
                when (str("step")) {
                    "started" -> getString(R.string.ev_waiting_started)
                    "approved" -> getString(if (str("with") == "screen_lock") R.string.ev_waiting_approved_screen_lock else R.string.ev_waiting_approved, role)
                    "completed" -> getString(R.string.ev_waiting_completed)
                    "cancelled" -> getString(R.string.ev_waiting_cancelled)
                    "expired" -> getString(R.string.ev_waiting_expired)
                    else -> getString(
                        R.string.ev_waiting_dropped,
                        if (str("code") == "re_pair") getString(R.string.ev_dropped_re_pair) else why(str("code")),
                    )
                }
            }
            "group" -> {
                val item = when (str("item")) {
                    "add_leader" -> getString(R.string.ev_group_add_leader)
                    "suggestion" -> getString(R.string.ev_group_suggestion)
                    "log_request" -> getString(R.string.ev_group_log_request)
                    else -> str("item")
                }
                when (str("step")) {
                    "asked" -> getString(R.string.ev_group_asked)
                    "joined" -> getString(R.string.ev_group_joined)
                    "left" -> getString(R.string.ev_group_left)
                    "lost" -> getString(R.string.ev_group_lost)
                    "accepted" -> getString(R.string.ev_group_accepted, item)
                    "declined" -> getString(R.string.ev_group_declined, item)
                    else -> getString(R.string.ev_group_ended)
                }
            }
            "phone_secret" -> {
                val role = getString(if (str("role") == "partner") R.string.role_partner else R.string.role_owner)
                getString(
                    when (str("step")) {
                        "set" -> R.string.ev_secret_set
                        "changed" -> R.string.ev_secret_changed
                        "removed" -> R.string.ev_secret_removed
                        else -> R.string.ev_secret_cleared
                    },
                    role,
                )
            }
            "screen_lock" -> getString(
                when {
                    str("step") == "on" -> R.string.ev_screen_lock_on
                    str("why") == "lock_removed" -> R.string.ev_screen_lock_removed
                    else -> R.string.ev_screen_lock_off
                }
            )
            "wifi" -> getString(if (str("step") == "on") R.string.ev_wifi_on else R.string.ev_wifi_off)
            "phone_secret_wrong" -> getString(
                R.string.ev_secret_wrong,
                getString(if (str("role") == "partner") R.string.role_partner else R.string.role_owner),
            )
            "partner_ready" -> getString(
                when (str("step")) {
                    "ready" -> R.string.ev_partner_ready
                    "expired" -> R.string.ev_partner_ready_expired
                    else -> R.string.ev_partner_ready_stopped
                }
            )
            "self_check" -> {
                val problems = (data["problems"] as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }
                if (problems.isEmpty()) getString(R.string.ev_self_check_ok)
                else getString(R.string.ev_self_check, problems.joinToString("; "))
            }
            "app" -> when (str("step")) {
                "released" -> getString(R.string.ev_app_released, str("package"))
                "resuspended" -> getString(R.string.ev_app_resuspended, str("package"))
                else -> getString(R.string.ev_app_suspended, str("package"))
            }
            "update" -> when (str("step")) {
                "installed" -> getString(R.string.ev_update_installed, str("version"))
                "outside" -> getString(R.string.ev_update_outside, str("version"))
                "failed" -> getString(R.string.ev_update_failed)
                else -> getString(R.string.ev_update_installing, str("version"))
            }
            else -> (entry["kind"] as? Json.Str)?.value.orEmpty()
        }
    }

    fun describe(kind: PendingKind, data: Json.Obj): String = describePending(host, kind, data)
}

/**
 * A countdown in words, for the main screen and the countdown notification.
 * It never names the user's apps or sites (docs/src/design/invariants.md, "No monitoring").
 */
fun describePending(context: Context, kind: PendingKind, data: Json.Obj): String = when (kind) {
    PendingKind.CONFIG -> context.getString(R.string.pending_config)
    PendingKind.KEY_ADD -> context.getString(R.string.pending_key_add)
    PendingKind.KEY_REMOVE -> context.getString(
        if ((data["role"] as? Json.Str)?.value == "partner") R.string.pending_partner_remove else R.string.pending_key_remove
    )
    PendingKind.PARTNER_REMOVE -> context.getString(
        if (data["public_key"] != null) R.string.pending_partner_remove_one else R.string.pending_partner_remove
    )
    PendingKind.RULE -> context.getString(R.string.pending_rule)
    PendingKind.EXIT -> context.getString(R.string.pending_exit)
    PendingKind.KEY_REPLACEMENT -> context.getString(R.string.pending_key_replacement)
    PendingKind.UPDATE -> context.getString(R.string.pending_update, (data["version"] as? Json.Str)?.value ?: "?")
}
