// The elements a mounted effect's stylesheets animate (issue #5391, R5391000). jsdom has no `getAnimations`, so
// this reads the sheets as `layerEstimate.ts` does: each element's matching rules, in source order, and the last
// `animation` or `animation-name` among them decides. Selectors with a pseudo-element and rules under an `@media`
// are skipped (the reduced-motion blocks are proven by their own tests, and the root-flag rules count here). The
// Cypress spec `layer-budgets.cy.tsx` counts the real ones in a browser.

import type { Sheet } from "./cssSheet.ts";

const NONE = /^none\b/;
const IMPORTANT = "!important";

/** The animation value a rule sets, `animation-name` or the shorthand, or undefined when it sets neither. */
function animationValue(decls: Map<string, string>): string | undefined {
  return decls.get("animation-name") ?? decls.get("animation");
}

function stripImportant(value: string): string {
  const trimmed = value.trim();
  return trimmed.endsWith(IMPORTANT) ? trimmed.slice(0, -IMPORTANT.length).trim() : trimmed;
}

/** Every element of `root` (itself included) that the sheets give an animation, selector weight ignored. */
export function animatedElements(sheets: readonly Sheet[], root: Element): HTMLElement[] {
  const out: HTMLElement[] = [];
  for (const el of [root, ...root.querySelectorAll("*")]) {
    if (!(el instanceof HTMLElement)) continue;
    let value: string | undefined;
    for (const sheet of sheets) {
      for (const rule of sheet.rules) {
        if (rule.media !== null) continue;
        const own = animationValue(rule.decls);
        if (own === undefined) continue;
        const hit = rule.selectors.some((selector) => {
          if (selector.includes("::")) return false;
          try {
            return el.matches(selector);
          } catch (error) {
            throw new Error(`animatedElements: cannot match the selector ${selector}`, { cause: error });
          }
        });
        if (hit) value = own;
      }
    }
    if (value !== undefined && !NONE.test(stripImportant(value))) out.push(el);
  }
  return out;
}
