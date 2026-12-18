// The QuitLock book: docs/src, built with Starlight into docs/dist and
// served by Cloudflare at https://quitlock.org/.
import { defineConfig } from "astro/config";
import { satteri } from "@astrojs/markdown-satteri";
import starlight from "@astrojs/starlight";
import { githubAlerts, pageLinks } from "./site/markdown.mjs";
import { sidebarFromSummary } from "./site/sidebar.mjs";

export default defineConfig({
  site: "https://quitlock.org",
  srcDir: "./site",
  outDir: "./dist",
  // guide/install.md is built as /guide/install.html, the address the
  // mdBook site used, so old links keep working.
  build: { format: "preserve" },
  trailingSlash: "never",
  markdown: {
    processor: satteri({ mdastPlugins: [pageLinks, githubAlerts] }),
  },
  integrations: [
    starlight({
      title: "QuitLock",
      description:
        "QuitLock: a free, open-source Android app. In the way of adult content, out of the way of everything else.",
      logo: { src: "./src/images/logo.svg" },
      favicon: "/favicon.svg",
      social: [
        { icon: "github", label: "GitHub", href: "https://github.com/T342guy/Quitlock" },
        { icon: "blueSky", label: "Bluesky", href: "https://bsky.app/profile/quitlock.org" },
      ],
      editLink: { baseUrl: "https://github.com/T342guy/Quitlock/edit/main/docs/" },
      sidebar: sidebarFromSummary(new URL("./src/SUMMARY.md", import.meta.url)),
      customCss: ["./site/styles/quitlock.css"],
    }),
  ],
});
