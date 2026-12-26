package org.quitlock.core

/**
 * QuitLock's own blocklist, beside the one in the config
 * (docs/src/guide/app-lists.md): apps found to get around the DNS filter,
 * such as those with a VPN, a proxy, their own secure DNS or a whole other
 * system built in. Every armed phone suspends them, apps installed before
 * arming included, whatever its config says, unless its `allowlist` names
 * them. Adding a name there loosens, so it waits out the delay
 * ([AppRules.reason]).
 *
 * A release adds a name as one is found and checked, and only once the
 * project owner has approved it, as
 * docs/src/dev/decisions.md, "The standard blocklist (2026-12-20)" says.
 * Each entry gets a comment saying why, and the same reason on the page
 * above, in the same change.
 */
object StandardBlocklist {
    /** Package names, each with a comment saying why it is here. */
    val PACKAGES: Set<String> = setOf(
        // Proxy and tunnel apps, made to get around network filters. The VPN
        // rule suspends one with a VPN service whether it is named here or
        // not. A proxy one runs on the phone can carry other apps' traffic
        // around the filter as well (docs/src/dev/open-items.md, "Not yet checked").
        // Added 2026-12-20 with the owner's approval.
        "org.torproject.android", // Orbot: Tor, with a proxy and no VPN in its Power User Mode.
        "com.psiphon3", // Psiphon: a tunnel, with a browser of its own.
        "com.v2ray.ang", // v2rayNG: a "Proxy only" mode.
        "com.v2ray.ang.fdroid", // v2rayNG's F-Droid build (its build file's "fdroid" flavour).
        "com.github.shadowsocks", // Shadowsocks: a "Proxy only" mode.
        "com.github.metacubex.clash.meta", // Clash Meta: a proxy client.
        "io.nekohasekai.sfa", // sing-box: a proxy client.
        "app.hiddify.com", // Hiddify: a proxy client.
        "moe.nb4a", // NekoBox: a proxy client.
        "pan.alexander.tordnscrypt.gp", // InviZible Pro, on the Play Store: Tor and I2P, with proxies. Added 2026-12-26.
        "org.mhatta.rakkyo", // Rakkyo: a proxy through Tor, with no VPN. Added 2026-12-26.
        "ru.evgeniy.dpitunnelcli", // DPI Tunnel v2: a proxy with its own DNS, no VPN; its page says it needs root. Added 2026-12-26.

        // Apps that look names up through their own DNS over HTTPS, which the
        // phone's Private DNS never sees, for a site that hosts adult content
        // among other things (Pixiv). Read in their source, not tried on a
        // phone. Added 2026-12-23 with the owner's approval.
        "com.perol.asdpl.play.pixivez.libre", // Pix-EzViewer's F-Droid build: its own DNS by default.
        "com.perol.asdpl.play.pixivez", // Pix-EzViewer's other builds (its build file's "git" and "play" flavours).
        "top.kagg886.pmf", // Pixiv-MultiPlatform: its own DNS, or a proxy, as a setting.
        "com.mrl.pixiv", // PiPixiv: its own DNS, as a setting. Added 2026-12-26.

        // Readers and a search app that load from many sites, adult ones among
        // them if the user turns those on, and have DNS over HTTPS as a
        // setting. So unlike in other apps, the phone's filter does not stop
        // what they load. Read in their source, not tried on a phone. Added
        // 2026-12-26 with the owner's approval.
        "com.amanoteam.kahon", // Kahon, comics.
        "com.gent8.taison", // Taison, comics.
        "io.github.landwarderer.futon", // Futon, comics and novels.
        "org.draken.usagi", // Usagi, comics; a tunnel of its own as well.
        "org.haziffe.dropsauce", // DropSauce, comics and novels.
        "com.prajwalch.torrentsearch", // Torrent Search.

        // A whole other system inside an app: its browser is not one Android
        // knows of, and it can use any DNS. Only their store pages and the
        // names of their libraries were read. Added 2026-12-26 with the
        // owner's approval.
        "com.clone.android.dual.space", // Virtual Master: a second Android on the phone.
        "com.redfinger.global", // Redfinger: a second Android, on a server.
        "tech.ula", // UserLAnd: Linux with a desktop and Firefox.
        "com.devwithzachary.completelinuxinstaller", // Complete Linux Installer: Linux with a desktop.
        "com.ivarna.fluxlinux", // FluxLinux: Linux with a desktop.
        "com.limbo.emu.main", // Limbo: a whole PC.
        "com.thothterm.arch", // ThothTerm Rolling: Arch Linux.
        "com.thothterm.debian", // ThothTerm, ThothDock: Debian.
        "com.thothterm.security", // ThothTerm Security: Arch Linux.
        "com.thothterm.ubuntu", // ThothTerm Resolute: Ubuntu.
    )
}
