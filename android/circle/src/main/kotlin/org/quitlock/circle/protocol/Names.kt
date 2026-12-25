/*
 * Nicknames, titles and roles (docs/src/protocol/group-server.md, "Names and roles"). They are
 * text for people to read. What a leader may approve is decided by their key.
 */
package org.quitlock.circle.protocol

import java.text.Normalizer

/** What a person can do on the server. */
enum class GroupRole(val wire: String, val label: String) {
    /** A leader who also manages people and the server. */
    ADMIN("admin", "Admin"),

    /** Sees every phone, suggests changes and approves with their key. */
    LEADER("leader", "Leader"),

    /** Sees their own phone. */
    MEMBER("member", "Member");

    val leads: Boolean get() = this != MEMBER

    companion object {
        fun of(wire: String?): GroupRole? = entries.firstOrNull { it.wire == wire }
    }
}

object Names {
    const val MAX_NICKNAME = 32
    const val MAX_TITLE = 40

    /** [text] as a nickname or alias, tidied, or null if it cannot be one. */
    fun nickname(text: String): String? = tidy(text, MAX_NICKNAME)

    /** [text] as a title, tidied, or null if it cannot be one. */
    fun title(text: String): String? = tidy(text, MAX_TITLE)

    /**
     * [text] from a server, fit to show: on one line, without the characters
     * a name may not have, and at most [max] long. For what is not refused
     * but only cleaned, such as a note. A phone's Android may also be too old
     * to know a letter or an emoji the server took, and leaving that out is
     * better than leaving out the leader.
     */
    fun shown(text: String, max: Int): String {
        val clean = StringBuilder()
        text.replace(SPACES, " ").codePoints().filter { Character.getType(it).toByte() !in HIDDEN }.limit(max.toLong()).forEach(clean::appendCodePoint)
        return clean.toString().trim()
    }

    /** The same for two nicknames people would read as one, such as "Dana" and "dana". */
    fun key(nickname: String): String =
        Normalizer.normalize(nickname, Normalizer.Form.NFKC).lowercase().replace(" ", "")

    /**
     * How a person is named everywhere: "Dana · Youth pastor (Leader)". The
     * role shows whenever the title says something else, so a title can never
     * hide what a person really is.
     */
    fun full(nickname: String, title: String, role: GroupRole): String =
        "$nickname · ${titleAndRole(title, role)}"

    /** "Youth pastor (Leader)", or just "Leader" when the title says that already. */
    fun titleAndRole(title: String, role: GroupRole): String =
        if (key(title) == key(role.label)) role.label else "$title (${role.label})"

    private fun tidy(text: String, max: Int): String? {
        val tidy = Normalizer.normalize(text, Normalizer.Form.NFC).trim().replace(SPACES, " ")
        if (tidy.isEmpty() || tidy.codePointCount(0, tidy.length) > max) return null
        // Letters and digits must be there, and nothing invisible: characters
        // that turn text around or hide in it could make one name look like another.
        if (tidy.codePoints().noneMatch(Character::isLetterOrDigit)) return null
        if (tidy.codePoints().anyMatch { Character.getType(it).toByte() in HIDDEN }) return null
        return tidy
    }

    private val SPACES = Regex("\\s+")
    private val HIDDEN = setOf(
        Character.CONTROL, Character.FORMAT, Character.SURROGATE, Character.PRIVATE_USE, Character.UNASSIGNED,
        Character.LINE_SEPARATOR, Character.PARAGRAPH_SEPARATOR,
    )
}
