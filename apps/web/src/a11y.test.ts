// #7363, read off the sources: R7363000's one `main`, R7363004's focus rings.

import { readFileSync } from "node:fs";
import { dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { parseSheet } from "./test/cssSheet.ts";
import { cssFiles, files } from "./test/sourceFiles.ts";

const SRC = dirname(fileURLToPath(import.meta.url));
const rel = (path: string): string => relative(SRC, path).replaceAll("\\", "/");

describe("R7363000 one main landmark", () => {
  const DRAWN_IN = ["main.tsx", "shell/MenuShell.tsx"];

  it("R7363000 only the shell's column and the app's wrapper draw a main landmark, so no screen draws a second", () => {
    const drawing = files(SRC, ".tsx", { excludeTests: true })
      .filter((path) => /<main[\s>]|role=["']main["']/u.test(readFileSync(path, "utf8")))
      .map(rel)
      .sort();
    expect(drawing).toEqual(DRAWN_IN);
  });
});

describe("R7363004 a focused control shows a ring", () => {
  /** Focused, these draw no ring, each for its reason. */
  const RINGLESS: Record<string, string> = {
    ".tavern.app-shell .notice:focus": "a notice the screen focuses for a reader to read (tabindex -1), not a control",
    ".code-field .code-field__input:focus": "the code's segments draw the ring (`:focus-within`), as the input draws nothing",
    ".code-field .code-field__input:focus-visible": "the code's segments draw the ring (`:focus-within`), as the input draws nothing",
  };
  const NO_OUTLINE = /^(?:none|0)(?:\s*!important)?$/u;
  const drawn = (value: string | undefined): boolean => value !== undefined && !NO_OUTLINE.test(value.trim());

  function offenders(css: string): string[] {
    const sheet = parseSheet(css);
    // Selectors whose rule draws a ring, for a `:focus` rule that leaves it to `:focus-visible`.
    const ringed = new Set(
      sheet.rules
        .filter((rule) => drawn(rule.decls.get("outline")) || drawn(rule.decls.get("box-shadow")))
        .flatMap((rule) => rule.selectors),
    );
    return sheet.rules.flatMap((rule) => {
      const outline = rule.decls.get("outline");
      if (outline === undefined || !NO_OUTLINE.test(outline.trim())) return [];
      if (drawn(rule.decls.get("box-shadow")) || rule.decls.has("border-color")) return [];
      return rule.selectors.filter(
        (selector) =>
          /:focus(?!-within)/u.test(selector) &&
          RINGLESS[selector] === undefined &&
          !ringed.has(selector.replace(/:focus(?![-\w])/gu, ":focus-visible")),
      );
    });
  }

  it("R7363004 the check finds a focus rule that takes the outline away and draws nothing", () => {
    expect(offenders(".a:hover, .a:focus { outline: none; background: red; }")).toEqual([".a:focus"]);
    expect(offenders(".a:focus { outline: none; } .a:focus-visible { outline: 2px solid red; }")).toEqual([]);
    expect(offenders(".a:focus-visible { outline: 0; box-shadow: 0 0 0 2px red; }")).toEqual([]);
    expect(offenders(".a:focus { outline: none; border-color: red; }")).toEqual([]);
    expect(offenders(".a:focus-within .b { outline: none; }")).toEqual([]);
  });

  it("R7363004 no sheet takes the browser's ring off a focused control without one of its own", () => {
    const found = cssFiles(SRC)
      .sort()
      .flatMap((path) => offenders(readFileSync(path, "utf8")).map((selector) => `${rel(path)}: ${selector}`));
    expect(found).toEqual([]);
  });

  it("R7363004 each ringless selector still stands in a sheet, so the list only names what is there", () => {
    const all = new Set(cssFiles(SRC).flatMap((path) => parseSheet(readFileSync(path, "utf8")).rules.flatMap((rule) => rule.selectors)));
    expect(Object.keys(RINGLESS).filter((selector) => !all.has(selector))).toEqual([]);
  });
});
