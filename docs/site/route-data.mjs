// Starlight route middleware, for search engines. It gives each page the
// address Cloudflare serves it at in its canonical link and its og:url, and
// describes QuitLock to them on the home page.
//
// The pages are built as .html files (build.format "preserve", so old mdBook
// links keep working), and Starlight takes those file names as the addresses:
// /guide/install.html, and /index.html for the home page. Cloudflare redirects
// both to /guide/install and /, the addresses the sitemap lists, so search
// engines were told two addresses for every page.
import { defineRouteMiddleware } from "@astrojs/starlight/route-data";

export const onRequest = defineRouteMiddleware((context) => {
  const { head } = context.locals.starlightRoute;
  for (const entry of head) {
    const attrs = entry.attrs ?? {};
    if (entry.tag === "link" && attrs.rel === "canonical") attrs.href = servedAddress(attrs.href);
    if (entry.tag === "meta" && attrs.property === "og:url") attrs.content = servedAddress(attrs.content);
  }
  if (servedAddress(context.url.pathname) === "/") {
    head.push({ tag: "script", attrs: { type: "application/ld+json" }, content: JSON.stringify(app) });
  }
});

// What QuitLock is, as schema.org structured data (https://schema.org/SoftwareApplication).
const app = {
  "@context": "https://schema.org",
  "@type": "SoftwareApplication",
  name: "QuitLock",
  description:
    "A free, open-source Android app that filters the whole phone, locks the filter in place, and makes itself slow to remove.",
  url: "https://quitlock.org/",
  applicationCategory: "UtilitiesApplication",
  operatingSystem: "Android",
  offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
  license: "https://www.gnu.org/licenses/gpl-3.0.html",
  sameAs: ["https://github.com/T342guy/Quitlock", "https://bsky.app/profile/quitlock.org"],
};

/** https://quitlock.org/guide/install.html → …/guide/install; …/index.html → …/ */
export function servedAddress(url) {
  return String(url).replace(/index\.html$/, "").replace(/\.html$/, "");
}
