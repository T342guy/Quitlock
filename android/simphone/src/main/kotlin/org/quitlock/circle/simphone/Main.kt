/*
 * A simulated phone at the command line, for trying a server out by hand:
 *
 *   ./gradlew :simphone:installDist
 *   simphone/build/install/simphone/bin/simphone http://localhost:8080 Sam
 *
 * It is forgotten when the program ends. It reads commands from standard
 * input, so a script can drive it.
 */
package org.quitlock.circle.simphone

import dev.t342.tracemark.Preset
import dev.t342.tracemark.Tracemark
import org.quitlock.circle.protocol.Accepted
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.core.BundleResult
import org.quitlock.core.DelayTier
import org.quitlock.core.fingerprint
import kotlin.system.exitProcess

private const val PIN = "123456"
private const val HELP = """  join            ask the group to let this phone in
  sync            talk to the server
  inbox           what the group sent
  accept <n>      accept one, with the phone PIN      decline <n>
  status          how the phone is doing
  arm             turn protection on
  delay <tier>    change the delay here: short, medium, long or very_long
  exit            ask to remove QuitLock
  cancel          cancel the countdown or the waiting change
  skip <hours>    let time pass
  code            get a sign-in code                  log   send the app log
  leave           leave the group
  quit"""

fun main(args: Array<String>) {
    val address = args.getOrNull(0)?.let(ServerAddress::parse)
    if (address == null) {
        System.err.println("Use: simphone <server address> [name]")
        exitProcess(2)
    }
    Tracemark.install(Preset.Bare) {
        appName = "Simulated QuitLock"
        ringBuffer(500)
    }
    val phone = SimPhone(args.getOrNull(1) ?: "Sam", HttpTransport(), SimClock(live = true), pin = PIN)
    phone.setUp()
    println("${phone.name}'s phone is set up. Its PIN is $PIN. Type help for what it can do.")
    while (true) {
        print("> ")
        val words = (readlnOrNull() ?: return).trim().split(Regex("\\s+"))
        if (words[0] == "quit") return
        try {
            println(Shell(phone, address).run(words[0], words.getOrNull(1)))
        } catch (e: IllegalStateException) {
            println("Not now: ${e.message}")
        }
    }
}

private class Shell(private val phone: SimPhone, private val address: ServerAddress) {
    private val link get() = phone.link

    fun run(command: String, detail: String?): String = when (command) {
        "" -> ""
        "help" -> HELP
        "join" -> reply(link.join(address, phone.name)) + "\nCode: ${link.state?.joinCode ?: "none"}"
        "sync" -> reply(link.sync())
        "inbox" -> inbox()
        "accept" -> item(detail)?.let { accepted(link.accept(it, PIN)) } ?: "There is no such thing in the inbox."
        "decline" -> item(detail)?.let { link.decline(it.id); "Declined." } ?: "There is no such thing in the inbox."
        "status" -> status()
        "arm" -> phone.arm().let { "Armed." }
        "delay" -> DelayTier.entries.firstOrNull { it.wire == detail }?.let { result(phone.propose(phone.config.copy(delayTier = it))) } ?: "No such delay."
        "exit" -> result(phone.requestExit())
        "cancel" -> if (phone.countdown != null) "Countdown cancelled: ${phone.cancelCountdown()}" else "Waiting change cancelled: ${phone.cancelWaiting()}"
        "skip" -> detail?.toLongOrNull()?.let { phone.skip(it * 60 * 60 * 1000); "$it h later." } ?: "Skip how many hours?"
        "code" -> link.signInCode()?.let { "Alias ${it.alias}, code ${it.code}" } ?: "No code: the server did not give one."
        "log" -> if (link.sendLog()) "Log sent." else "The log did not arrive."
        "leave" -> if (link.leave()) "Left, and the server knows." else "Left. The server could not be told."
        else -> "There is no command $command. Type help."
    }

    private fun item(n: String?): Item? = link.state?.inbox?.getOrNull((n?.toIntOrNull() ?: 1) - 1)

    private fun inbox(): String {
        val state = link.state ?: return "This phone is in no group."
        return state.inbox.withIndex().joinToString("\n") { (i, item) ->
            val from = item.from?.let { state.leader(it)?.leader?.fullName } ?: "you, on the web"
            "${i + 1}. ${item.kind.wire} from $from${item.note.ifEmpty { null }?.let { ": $it" }.orEmpty()}"
        }.ifEmpty { "Nothing in the inbox." }
    }

    private fun status(): String = buildString {
        appendLine("Protection: ${phone.lifecycle.name.lowercase()}, delay ${phone.config.delayTier.wire}")
        appendLine("Partners: ${phone.partnerKeys.joinToString { fingerprint(it) }.ifEmpty { "none" }}")
        appendLine("Waiting: ${phone.waitingType ?: "nothing"}")
        appendLine("Counting down: ${phone.countdown?.let { "${it.kind.wire}, ${it.countdown.remainingMs / 60_000} min left" } ?: "nothing"}")
        append("Group: ${link.state?.let { if (it.joined) it.group else "asked to join" } ?: "none"}")
    }

    private fun reply(reply: ServerReply?): String = when (reply) {
        null -> "The server could not be reached."
        is ServerReply.Refused -> "Refused: ${reply.why.wire}"
        is ServerReply.Asked -> "Asked ${reply.group}. A leader has to accept."
        is ServerReply.Synced -> "In ${reply.group} as ${reply.alias}. ${reply.items.size} in the inbox."
        is ServerReply.SignInCode, ServerReply.Done -> "Done."
    }

    private fun accepted(accepted: Accepted): String = when (accepted) {
        is Accepted.Done -> result(accepted.result)
        else -> accepted.toString()
    }

    private fun result(result: BundleResult) = listOf(result.code.wire, result.effect).filter(String::isNotEmpty).joinToString(", ")
}
