// /llms.txt, the book's index for language models: built by site/llms.mjs.
import { llmsIndex, text } from "../llms.mjs";

export const prerender = true;

export async function GET() {
  return text(await llmsIndex());
}
