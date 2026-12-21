// /llms-full.txt, the whole book in one file for language models: built by site/llms.mjs.
import { llmsFull, text } from "../llms.mjs";

export const prerender = true;

export async function GET() {
  return text(await llmsFull());
}
