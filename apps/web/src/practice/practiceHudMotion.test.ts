// R200: the lesson HUD's thinking line holds still both under the operating
// system's `prefers-reduced-motion` preference and under the settings panel's
// "Reduce motion" switch (`<html data-reduce-motion="true">`, index.css).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

function sheet(): string {
  const path = join(dirname(fileURLToPath(import.meta.url)), "practice.css");
  return readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
}

/** The text inside `@media (prefers-reduced-motion: reduce) { ... }`. */
function mediaBlock(css: string): string {
  const marker = "@media (prefers-reduced-motion: reduce)";
  const start = css.indexOf(marker);
  if (start === -1) throw new Error("reduced-motion media query not found");
  const open = css.indexOf("{", start);
  if (open === -1) throw new Error("reduced-motion media query has no block");
  let depth = 0;
  for (let i = open; i < css.length; i += 1) {
    if (css[i] === "{") depth += 1;
    if (css[i] === "}") {
      depth -= 1;
      if (depth === 0) return css.slice(open + 1, i);
    }
  }
  throw new Error("reduced-motion media query block is unbalanced");
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** Every `{ ... }` body for `selector` in `css`. */
function ruleBodies(css: string, selector: string): string[] {
  const pattern = new RegExp(`${escapeRegExp(selector)}\\s*\\{([^}]*)\\}`, "g");
  return [...css.matchAll(pattern)].map((match) => match[1] ?? "");
}

const SEL = '.practice-hud[data-thinking="true"]::after';
const ATTR = `:root[data-reduce-motion="true"] ${SEL}`;

describe("R200 practice.css", () => {
  it('R200 the thinking line holds still under the media query and under <html data-reduce-motion>', () => {
    const css = sheet();
    const media = mediaBlock(css);
    for (const declaration of ["left: 0;", "width: 100%;", "opacity: 0.6;", "transform: none;"]) {
      expect(ruleBodies(media, SEL).join("\n"), `${SEL} under the media query`).toContain(declaration);
      expect(ruleBodies(css, ATTR).join("\n"), `${ATTR} under the setting`).toContain(declaration);
    }
    expect(ruleBodies(css, ATTR).join("\n"), `${ATTR} stops the scan`).toMatch(/animation:\s*none/);
  });
});
