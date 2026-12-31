package org.quitlock.core

/**
 * QuitLock's own list of blocked sites, beside `url_blocklist` in the config
 * (docs/src/guide/browsers.md, "Sites QuitLock blocks"): search engines that
 * show adult results because nothing holds them to SafeSearch, and sites
 * that show other sites' pages under their own address. The DNS filter
 * cannot tell either from an ordinary site, since it sees only the address.
 *
 * Every armed phone blocks them, unless `url_allowlist` names the same
 * entry. Adding one there loosens, so it waits out the delay.
 *
 * It is a list of what is well known, not of everything
 * (docs/src/guide/limits.md). A release adds an entry once it has been
 * checked and the project owner has approved it, as
 * docs/src/dev/decisions.md, "Sites QuitLock blocks (2026-12-31)" says, and
 * the page above names it in the same change.
 *
 * Entries are Chromium URL filters: a host, which covers its subdomains, and
 * for a site with other uses the start of the path as well
 * (docs/src/dev/platform-facts.md, item 48).
 */
object StandardSites {
    /**
     * General search engines, blocked while SafeSearch is on. The default
     * DNS filter holds Google, Bing, DuckDuckGo and Yandex's main sites to
     * their safe results, so those stay open; it does so for none of these.
     * Checked, and approved by the owner, 2026-12-31.
     */
    val SEARCH_ENGINES: Set<String> = setOf(
        // CleanBrowsing's filter holds these two to safe results. The default filter does not.
        "search.brave.com",
        "ecosia.org",

        "search.yahoo.com", // Every country's Yahoo Search but Japan's.
        "search.yahoo.co.jp",
        "search.aol.com", // Yahoo's results.
        "startpage.com", // Google's results, without Google's SafeSearch lock.
        "qwant.com",
        "mojeek.com",
        "kagi.com",
        "presearch.com",
        "gibiru.com",
        "metager.org",
        "metager.de",
        "dogpile.com",
        "webcrawler.com",
        "info.com",
        "search.disconnect.me",
        "lukol.com",
        "oscobo.com",
        "etools.ch",
        "stract.com",
        "yep.com",
        "andisearch.com",
        "lilo.org",
        "zapmeta.com",
        "entireweb.com",
        "search.com",
        "4get.ca",
        "searx.space", // Not an engine: the directory of public SearXNG servers, each a search engine.

        // DuckDuckGo's other addresses. The filter locks duckduckgo.com and www. alone.
        "html.duckduckgo.com",
        "lite.duckduckgo.com",
        "start.duckduckgo.com",
        "noai.duckduckgo.com",

        // The Yandex sites the default filter leaves unlocked: only their
        // search, image and video pages, since the rest is not a search engine.
        "yandex.kz/search",
        "yandex.kz/images",
        "yandex.kz/video",
        "yandex.com.tr/search",
        "yandex.com.tr/images",
        "yandex.com.tr/gorsel", // Images, in Turkish.
        "yandex.com.tr/video",
        "yandex.com.ge/search",
        "yandex.com.ge/images",
        "yandex.com.ge/video",
    )

    /**
     * Sites that show any other site's pages under their own address, blocked
     * whatever the settings. Checked, and approved by the owner, 2026-12-31.
     */
    val PAGE_COPIES: Set<String> = setOf(
        // Whole pages translated. Translating text, and Chrome's own page translation, go elsewhere.
        "translate.goog", // Google.
        "translated.turbopages.org", // Yandex.

        // Web archives. The rest of archive.org is a library, and stays open.
        "web.archive.org",
        "archive.today", // One archive with seven addresses.
        "archive.ph",
        "archive.is",
        "archive.li",
        "archive.md",
        "archive.vn",
        "archive.fo",
        "ghostarchive.org",

        // Web proxies.
        "croxyproxy.com",
        "croxyproxy.net",
        "croxyproxy.rocks",
        "blockaway.net",
        "proxyium.com",
        "proxysite.com",
    )

    /** What QuitLock blocks of its own accord under [config]: an entry the allowed sites name is left out. */
    fun blocked(config: Config): Set<String> {
        val all = if (config.forceSafeSearch) PAGE_COPIES + SEARCH_ENGINES else PAGE_COPIES
        return all - config.urlAllowlist
    }

    /**
     * The whole blocklist for a browser under [config], each part sorted.
     * QuitLock's entries come first: Chromium reads only the first 1500 (1000
     * before 2025, docs/src/dev/platform-facts.md, item 48), and the config's
     * list may hold [Config.MAX_LIST], which must not push them out.
     */
    fun forBrowsers(config: Config): List<String> {
        val own = blocked(config)
        return own.sorted() + (config.urlBlocklist - own).sorted()
    }
}
