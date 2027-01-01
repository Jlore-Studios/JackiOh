// The shared off-face marks stack (`OffFaceMarks.tsx`) behind a phone held upright: one stack draws
// the duel's field badges and a Battlegrounds table's badges alike. The fold keeps the face's order
// behind one "+n", the Durability and attacks-left marks ride beside the fold outside the measure, and
// each caller's chrome passes through untouched.

import type { Keyword } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { boardMarksOf } from "../cards/BoardMarks.tsx";
import { OffFaceMarks } from "./OffFaceMarks.tsx";

/** Four drawable marks, in the face's order, with the face's words beside them. */
const CHIPS: Keyword[] = [{ kind: "Rush" }, { kind: "Lifesteal" }, { kind: "Windfury" }, { kind: "Poisonous" }];
const WORDS = ["Rush", "Lifesteal", "Windfury", "Poisonous"];
const wordsOf = (keyword: Keyword): string => WORDS[CHIPS.indexOf(keyword)] ?? keyword.kind;

/** A measure with no room for a named mark: every render overflows, down to the "+n" alone. */
const alwaysFull = (): boolean => true;
/** A measure with room for the face's own cap: nothing overflows. */
const neverFull = (): boolean => false;
const noBox = (): Element | null => null;

function renderStack(foldOpens: boolean, overflows: (stack: HTMLElement) => boolean = alwaysFull, className = "field-badges"): void {
  render(
    <OffFaceMarks
      className={className}
      chips={CHIPS}
      most={2}
      wordsOf={wordsOf}
      join=", "
      marks={boardMarksOf([{ kind: "Durability", n: 2 }], ["Durability 2"])}
      overflows={overflows}
      boxOf={noBox}
      foldOpens={foldOpens}
      chrome={<span data-testid="chrome">control</span>}
    />,
  );
}

afterEach(() => {
  cleanup();
});

describe("off-face marks fold in face order behind one +n", () => {
  it("a full stack draws no named mark: the +n counts every chip in the face's order", () => {
    renderStack(false);
    expect(document.querySelectorAll(".field-badges .keyword-icon")).toHaveLength(0);
    const more = document.querySelector<HTMLElement>(".field-badges .cf-kw-more")!;
    expect(more.textContent).toBe("+4");
    expect(more.getAttribute("aria-label")).toBe("Rush, Lifesteal, Windfury, Poisonous");
    expect(more.getAttribute("title")).toBe("Rush, Lifesteal, Windfury, Poisonous");
  });

  it("a stack with room draws the face's cap and folds the rest behind the +n", () => {
    renderStack(false, neverFull);
    expect([...document.querySelectorAll(".field-badges .keyword-icon")].map((mark) => mark.getAttribute("data-keyword"))).toEqual([
      "Rush",
      "Lifesteal",
    ]);
    const more = document.querySelector<HTMLElement>(".field-badges .cf-kw-more")!;
    expect(more.textContent).toBe("+2");
    expect(more.getAttribute("aria-label")).toBe("Windfury, Poisonous");
  });

  it("BoardMarks ride beside the fold, outside it, and caller chrome passes through untouched", () => {
    renderStack(false);
    const stack = document.querySelector(".field-badges")!;
    const durability = stack.querySelector('[data-mark="durability"]');
    expect(durability?.getAttribute("data-n")).toBe("2");
    expect(durability?.closest(".keywords")).toBeNull();
    const chrome = screen.getByTestId("chrome");
    expect(stack.contains(chrome)).toBe(true);
    // The chrome draws before the marks, as the duel's Activate control does.
    expect(stack.firstElementChild).toBe(chrome);
  });

  it("the wrapper keeps the caller's classes, so each screen's styles and selectors match", () => {
    renderStack(false, alwaysFull, "field-badges table-badges");
    const stack = document.querySelector(".field-badges.table-badges");
    expect(stack, "both classes on one wrapper").not.toBeNull();
  });

  it("foldOpens draws the button fold, which opens the folded list in face order", () => {
    renderStack(true);
    const more = document.querySelector<HTMLElement>(".field-badges .cf-kw-more")!;
    expect(more.tagName).toBe("BUTTON");
    expect(screen.queryByTestId("folded-keywords-full")).toBeNull();
    fireEvent.click(more);
    expect(screen.getByTestId("folded-keywords-full").textContent).toBe("Rush, Lifesteal, Windfury, Poisonous");
  });

  it("a plain fold opens nothing: it is a mark, not a button", () => {
    renderStack(false);
    const more = document.querySelector<HTMLElement>(".field-badges .cf-kw-more")!;
    expect(more.tagName).toBe("SPAN");
    fireEvent.click(more);
    expect(screen.queryByTestId("folded-keywords-full")).toBeNull();
  });
});
