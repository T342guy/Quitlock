import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { docsSchema } from "@astrojs/starlight/schema";

// The pages stay in docs/src, where code and scripts cite them by path
// (docs/src/<section>/<page>.md), rather than Starlight's usual src/content/docs.
// SUMMARY.md is the sidebar's source, not a page.
export const collections = {
  docs: defineCollection({
    loader: glob({ base: "./src", pattern: ["**/[^_]*.md", "!SUMMARY.md"] }),
    schema: docsSchema(),
  }),
};
