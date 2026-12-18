// Every figure on the dashboard reads in fixed-width digits, so a Live poll that swaps in a new
// age or count never shifts the line around it. Shaped like no-raw-html.test.ts, but the sheet is
// read as text (Vitest stubs CSS imports, as apps/web/src/typography.test.ts notes), and the guarded
// declaration is built from pieces so this file does not match itself.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const sheet = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "styles.css"), "utf8");

/** The declaration this scan guards, built from pieces so this file stays clean. */
const PROP = ["font-variant", "numeric"].join("-");
const VALUE = ["tabular", "nums"].join("-");

/** The guarded declaration, in whatever spacing or case the stylesheet uses. */
const DECLARATION = (): RegExp => new RegExp(`${PROP}\\s*:\\s*${VALUE}`, "iu");

/** Ancestors whose rule reaches every tab's figures through inheritance. */
const ANCESTORS = ["body", "html", ":root", "#root", "*"];

const isAncestor = (selector: string): boolean => {
  const names = ANCESTORS.map((name) => name.replace(/[.*+?^${}()|[\]\\]/gu, "\\$&")).join("|");
  return new RegExp(`(^|[\\s,>+~])(?:${names})(?=$|[\\s,.:#\\[>+~])`, "u").test(selector);
};

type Rule = { selector: string; declarations: string };

/**
 * The stylesheet's top-level rules, comments stripped so a note never passes as a rule and
 * at-rules skipped so a dark-mode-only setting never passes as app-wide.
 */
const rules = (): Rule[] => {
  const clean = sheet.replace(/\/\*[\s\S]*?\*\//gu, "");
  const found: Rule[] = [];
  let rest = clean;
  while (rest.includes("{")) {
    const open = rest.indexOf("{");
    let depth = 0;
    let close = -1;
    for (let i = open; i < rest.length; i += 1) {
      if (rest[i] === "{") depth += 1;
      else if (rest[i] === "}") {
        depth -= 1;
        if (depth === 0) {
          close = i;
          break;
        }
      }
    }
    if (close < 0) break;
    const selector = rest.slice(0, open).trim();
    if (!selector.startsWith("@")) found.push({ selector, declarations: rest.slice(open + 1, close) });
    rest = rest.slice(close + 1);
  }
  return found;
};

describe("tabular figures use fixed-width digits", () => {
  it("reaches the rules of the dashboard's one stylesheet", () => {
    expect(rules().length).toBeGreaterThan(10);
  });

  it("keeps an app-wide tabular-nums rule, so polled figures and chart readouts inherit it", () => {
    const setting = rules().filter((rule) => DECLARATION().test(rule.declarations));
    expect(setting.length).toBeGreaterThan(0);
    const wide = setting.filter((rule) => isAncestor(rule.selector));
    expect(
      wide.map((rule) => rule.selector),
      "a td-only or per-tab rule leaves the Live list items and the chart outside it",
    ).not.toEqual([]);
  });

  it("a narrowed selector does not count as app-wide", () => {
    for (const narrow of ["td", ".facts dd", "li", "output", "text"]) expect(isAncestor(narrow), narrow).toBe(false);
    for (const wide of ["body", "html", ":root"]) expect(isAncestor(wide), wide).toBe(true);
  });
});
