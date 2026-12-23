// #8772: after a tap a phone browser keeps the tapped element matching `:hover` until the next tap, so a card stays raised and a button lit. This
// PostCSS plugin moves every rule that asks for a positive `:hover` into `@media (hover: hover)`, where it applies only to a pointer that can hover.
// Write a plain `:hover` in a stylesheet. `vite.config.ts` and the component tests' Vite server (`e2e/cypress.config.ts`) both run it.

import type { CSSOptions } from "vite";

type PostcssPlugin = NonNullable<Exclude<CSSOptions["postcss"], string | undefined>["plugins"]>[number];

const HOVER_QUERY = "(hover: hover)";

/**
 * Classes whose rules stay ungated, because a tap's hover shows information there and no tap state does it instead.
 * `.card-name-hover` (cards/cards.css) is an art-first card's name: on a phone a tap is how you read it.
 */
const KEEPS_TAP_HOVER = [".card-name-hover"];

/** The index of the parenthesis closing the one at `open`. */
function closing(selector: string, open: number): number {
  let depth = 0;
  for (let at = open; at < selector.length; at += 1) {
    if (selector[at] === "(") depth += 1;
    else if (selector[at] === ")" && (depth -= 1) === 0) return at;
  }
  return selector.length;
}

/** `list` cut at its top-level commas. */
function splitList(list: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let from = 0;
  for (let at = 0; at < list.length; at += 1) {
    if (list[at] === "(") depth += 1;
    else if (list[at] === ")") depth -= 1;
    else if (list[at] === "," && depth === 0) {
      parts.push(list.slice(from, at));
      from = at + 1;
    }
  }
  parts.push(list.slice(from));
  return parts.map((part) => part.trim());
}

/** Whether `selector` matches only under a hover: a `:hover` outside every `:not()`. */
export function asksForHover(selector: string): boolean {
  let rest = selector;
  for (let not = rest.indexOf(":not("); not !== -1; not = rest.indexOf(":not(")) {
    rest = rest.slice(0, not) + rest.slice(closing(rest, not + ":not".length) + 1);
  }
  return /:hover(?![\w-])/.test(rest);
}

/** `selector` without the hover arguments of each `:is()` and `:where()` that has others, so `:is(:hover, :focus-visible)` keeps its focus look. */
function withoutHoverChoices(selector: string): string {
  const group = /:(?:is|where|not)\(/g;
  let out = "";
  let from = 0;
  for (let found = group.exec(selector); found !== null; found = group.exec(selector)) {
    const open = found.index + found[0].length - 1;
    const close = closing(selector, open);
    if (found[0] !== ":not(") {
      const choices = splitList(selector.slice(open + 1, close)).map(withoutHoverChoices);
      const others = choices.filter((choice) => !asksForHover(choice));
      out += selector.slice(from, open + 1) + (others.length > 0 ? others : choices).join(", ");
      from = close;
    }
    group.lastIndex = close;
  }
  return out + selector.slice(from);
}

/** Whether an `@media` list applies only where the pointer can hover: every query of it asks for `(hover: hover)`. */
function onlyHovering(params: string): boolean {
  return splitList(params).every((query) => !query.startsWith("not ") && /\(\s*hover\s*:\s*hover\s*\)/.test(query));
}

type Node = { type: string; name?: string; params?: string; parent?: Node | undefined };

function isGated(node: Node): boolean {
  for (let up = node.parent; up !== undefined; up = up.parent) {
    if (up.type === "atrule" && up.name === "media" && onlyHovering(up.params ?? "")) return true;
  }
  return false;
}

export function hoverGate(): PostcssPlugin {
  return {
    postcssPlugin: "jackioh-hover-gate",
    Once(root, { AtRule }) {
      const rules: Parameters<Parameters<typeof root.walkRules>[0]>[0][] = [];
      root.walkRules(/:hover/, (rule) => {
        rules.push(rule);
      });
      for (const rule of rules) {
        if (isGated(rule) || KEEPS_TAP_HOVER.some((name) => rule.selector.includes(name))) continue;
        const hovered = rule.selectors.filter(asksForHover);
        if (hovered.length === 0) continue;
        // What still matches without a hover stays where it was; the hover query goes right after it, so a mouse's cascade is unchanged.
        const still = rule.selectors.map(withoutHoverChoices).filter((selector) => !asksForHover(selector));
        const gate = new AtRule({ name: "media", params: HOVER_QUERY, source: rule.source });
        rule.after(gate);
        gate.append(rule.clone({ selectors: hovered }));
        if (still.length === 0) rule.remove();
        else rule.selectors = still;
      }
    },
  };
}
