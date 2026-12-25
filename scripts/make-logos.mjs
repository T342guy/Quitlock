#!/usr/bin/env node
// Makes every copy of the logo from the SVG files in docs/src/images/logo/:
// the phone app's vector drawables, the desktop app's icons, and the site's
// favicon and social card. Run it after changing one of those files, and
// commit what it wrote:
//
//   (cd docs && npm ci) && node scripts/make-logos.mjs
//
// It reads only what those files use: paths, groups that move, scale or
// fade, and gradients in the drawing's own units.

import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";

const root = new URL("..", import.meta.url).pathname;
// The social card is set in QuitLock's own fonts, not the computer's.
const fonts = mkdtempSync(`${tmpdir()}/quitlock-fonts-`);
writeFileSync(`${fonts}/fonts.conf`, `<fontconfig><dir>${root}desktop/gui/assets/fonts</dir><cachedir>${fonts}</cachedir></fontconfig>`);
process.env.FONTCONFIG_FILE = `${fonts}/fonts.conf`;
// Already there for the site, which Astro makes its images with.
const sharp = createRequire(`${root}docs/package.json`)("sharp");
const logos = `${root}docs/src/images/logo/`;
const drawables = `${root}android/app/src/main/res/drawable/`;
const assets = `${root}desktop/gui/assets/`;

const read = (name) => readFileSync(`${logos}${name}.svg`, "utf8");
const attributes = (tag) => Object.fromEntries([...tag.matchAll(/([\w-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]));

// --- Android vector drawables -------------------------------------------------

/** "#RRGGBB" and an opacity as Android's "#AARRGGBB". */
const argb = (color, opacity = 1) =>
  `#${Math.round(Number(opacity) * 255).toString(16).padStart(2, "0")}${color === "#000" ? "000000" : color.slice(1)}`.toUpperCase();

function gradients(svg) {
  const found = {};
  for (const [, kind, tag, stops] of svg.matchAll(/<(linear|radial)Gradient([^>]*)>(.*?)<\/\1Gradient>/gs)) {
    const a = attributes(tag);
    const shape =
      kind === "linear"
        ? `android:type="linear" android:startX="${a.x1}" android:startY="${a.y1}" android:endX="${a.x2}" android:endY="${a.y2}"`
        : `android:type="radial" android:centerX="${a.cx}" android:centerY="${a.cy}" android:gradientRadius="${a.r}"`;
    const items = [...stops.matchAll(/<stop([^>]*)\/>/g)].map(([, stop]) => {
      const s = attributes(stop);
      return `<item android:offset="${s.offset}" android:color="${argb(s["stop-color"], s["stop-opacity"])}" />`;
    });
    found[a.id] = { shape, items };
  }
  return found;
}

/**
 * `name`.svg as the drawable `out`, `size` dp square. `shrink` draws it that
 * much smaller about the centre: a launcher shows only the middle 72 of an
 * icon's 108 dp. `white` drops the colours, for a drawable Android tints.
 */
function drawable(name, out, note, { size = 108, shrink = 1, white = false } = {}) {
  const svg = read(name).replace(/<!--.*?-->/gs, "");
  const fills = gradients(svg);
  const lines = [];
  let depth = 1;
  const put = (line) => lines.push("    ".repeat(depth) + line);
  const open = (attrs) => {
    put(`<group${attrs}>`);
    depth++;
  };
  if (shrink !== 1) open(` android:pivotX="54" android:pivotY="54" android:scaleX="${shrink}" android:scaleY="${shrink}"`);
  /** The opacity of the group being read: a vector drawable's groups have none. */
  let fade = 1;
  for (const [tag] of svg.replace(/<defs>.*?<\/defs>/s, "").matchAll(/<(?:g|path|\/g)\b[^>]*>/g)) {
    const a = attributes(tag);
    if (tag === "</g>") {
      depth--;
      put("</group>");
      fade = 1;
    } else if (tag.startsWith("<g")) {
      const [, x, y] = a.transform?.match(/translate\((\S+) (\S+)\)/) ?? [];
      const [, scale] = a.transform?.match(/scale\((\S+)\)/) ?? [];
      fade = Number(a.opacity ?? 1);
      open(
        (a.id ? ` android:name="${a.id}"` : "") +
          (x !== undefined ? ` android:translateX="${x}" android:translateY="${y}"` : "") +
          (scale ? ` android:scaleX="${scale}" android:scaleY="${scale}"` : ""),
      );
    } else if (a.stroke) {
      put(
        `<path android:pathData="${a.d}" android:strokeColor="${argb(a.stroke, a["stroke-opacity"])}" android:strokeWidth="${a["stroke-width"]}" android:strokeLineCap="round" />`,
      );
    } else {
      // The keyhole's light is named, so that arming can turn it up.
      const alpha = fade !== 1 ? ` android:name="lit" android:fillAlpha="${fade}"` : "";
      const gradient = fills[a.fill.match(/^url\(#(.*)\)$/)?.[1]];
      const head = `<path${alpha} android:fillType="evenOdd" android:pathData="${a.d}"`;
      if (!gradient) {
        put(`${head} android:fillColor="${argb(white ? "#FFFFFF" : a.fill, a["fill-opacity"])}" />`);
        continue;
      }
      put(`${head}>`);
      put(`    <aapt:attr name="android:fillColor">`);
      put(`        <gradient ${gradient.shape}>`);
      for (const item of gradient.items) put(`            ${item}`);
      put(`        </gradient>`);
      put(`    </aapt:attr>`);
      put(`</path>`);
    }
  }
  if (shrink !== 1) {
    depth--;
    put("</group>");
  }
  writeFileSync(
    `${drawables}${out}.xml`,
    `<?xml version="1.0" encoding="utf-8"?>
<!-- ${note} Made by scripts/make-logos.mjs from docs/src/images/logo/${name}.svg. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="${size}dp"
    android:height="${size}dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
${lines.join("\n")}
</vector>
`,
  );
}

const icon = { shrink: 0.505 };
drawable("padlock", "logo", "QuitLock's logo.");
drawable("padlock-open", "logo_open", "The logo while QuitLock is not armed.");
drawable("padlock", "ic_launcher_foreground", "The app icon.", icon);
drawable("padlock-mono", "ic_launcher_monochrome", "The app icon in one colour, for themed icons.", { ...icon, white: true });
drawable("stop-sign", "logo_stop_sign", "The other logo to choose from.");
drawable("stop-sign", "ic_launcher_stop_sign_foreground", "The other app icon to choose from.", icon);
drawable("stop-sign-mono", "ic_launcher_stop_sign_monochrome", "The other app icon in one colour, for themed icons.", { ...icon, white: true });
drawable("padlock-small-mono", "ic_notification", "The small logo in one colour, for the status bar.", { size: 24, white: true });

// --- The desktop app and the site ---------------------------------------------

const png = (name, size) => sharp(Buffer.from(read(name)), { density: Math.max(72, (72 * size) / 108) }).resize(size, size).png().toBuffer();

/** A Windows icon file of these PNG images, each with its size. */
function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  images.forEach(([size, data], i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(size % 256, at);
    head.writeUInt8(size % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(data.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  return Buffer.concat([head, ...images.map(([, data]) => data)]);
}

writeFileSync(`${assets}icon-256.png`, await png("padlock", 256));
// Drawn 38 points wide in the window's header, so sharp at twice that.
writeFileSync(`${assets}logo-76.png`, await png("padlock", 76));
const sizes = [256, 64, 48, 32, 24, 16];
writeFileSync(`${assets}icon.ico`, ico(await Promise.all(sizes.map(async (n) => [n, await png(n > 30 ? "padlock" : "padlock-small", n)]))));

copyFileSync(`${logos}padlock-small.svg`, `${root}docs/public/favicon.svg`);
await sharp(readFileSync(`${root}docs/src/images/social-card.svg`))
  .composite([{ input: await png("padlock", 440), left: 700, top: 95 }])
  .png({ compressionLevel: 9, palette: true, quality: 95 })
  .toFile(`${root}docs/public/social-card.png`);
rmSync(fonts, { recursive: true });
