// #2932, #3257: on a phone held upright a field card's Activate control and keyword marks stand in the
// top-left corner of its own zone (FieldBadges.tsx), as siblings of the card that DEF never rotates;
// everywhere else they stay on the face. The marks that do not fit above the name plate fold into
// the "+n". The phone is `stubPhonePortrait`: jsdom has no media queries and no layout, so the fold is
// tested against a stubbed one (`stubLayout`); board-layout.cy.tsx measures the real one.

import { CATALOG } from "@jackioh/cards";
import type { ActivationView, PlayerView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { stubPhonePortrait } from "../test/phoneBar.ts";
import { baseView, emptySide, faceUpBackrow, unit } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import Game from "./Game.tsx";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";

const lookup = lookupFromDefs(CATALOG);

const PING: ActivationView = { ability: "ping", label: "Deal {damage} damage.", usesLeft: 1, usable: true };

let restore: (() => void) | null = null;

afterEach(() => {
  cleanup();
  restore?.();
  restore = null;
  vi.restoreAllMocks();
});

/** `b1` a unit with an Activate ability and two keywords that draw a mark; `t1` one that has only Taunt (drawn as a frame). */
function view(position: "ATK" | "DEF" = "ATK", activate = true): PlayerView {
  return baseView({
    you: emptySide("p1", {
      units: [
        unit("p1", {
          instanceId: "b1",
          defId: "classicplus-076-1",
          position,
          keywords: [{ kind: "Rush" }, { kind: "Can't Defend" }],
          activations: activate ? [PING] : [],
        }),
        unit("p1", { instanceId: "t1", keywords: [{ kind: "Taunt" }] }),
        null,
        null,
        null,
      ],
      backrow: [faceUpBackrow("p1", { instanceId: "fs1", defId: "classic-020", activations: [PING] }), null, null, null, null],
    }),
    opponent: emptySide("p2", { hand: { count: 0 } }),
  });
}

function renderGame(position: "ATK" | "DEF" = "ATK", activate = true, onAction: () => void = () => undefined): void {
  render(
    <CatalogContext.Provider value={lookup}>
      <Game view={view(position, activate)} legal={[]} onAction={onAction} />
    </CatalogContext.Provider>,
  );
}

const el = (id: string): HTMLElement => screen.getByTestId(id);

describe("#2932 a phone's field unit stands its Activate control and keyword marks in its zone's corner", () => {
  it("the zone holds a `.field-badges` stack beside the card, and the card's face holds neither", () => {
    restore = stubPhonePortrait(true);
    renderGame();
    const card = el("card-b1");
    const zone = card.parentElement;
    expect(zone?.classList.contains("zone")).toBe(true);
    const badges = zone?.querySelector(":scope > .field-badges");
    expect(badges, "the zone holds the stack").not.toBeNull();
    expect(badges?.parentElement, "a sibling of the card, not inside it").toBe(zone);
    expect(card.contains(badges ?? null)).toBe(false);
    expect(badges?.querySelector(".activate-control"), "the Activate control is in the stack").not.toBeNull();
    // R4747000: the marks run in the face's fixed line order (Can't Defend before Rush), not the view's arrival order.
    expect([...(badges?.querySelectorAll(".keyword-icon") ?? [])].map((mark) => mark.getAttribute("data-keyword"))).toEqual([
      "Can't Defend",
      "Rush",
    ]);
    expect(card.querySelector(".activate-controls, .activate-control"), "none on the face").toBeNull();
    expect(card.querySelector(".keywords, .keyword-icon"), "no marks on the face").toBeNull();
  });

  it("R3339000 the stack's marks and its +n are images with accessible names, as the face's are", () => {
    restore = stubPhonePortrait(true);
    stubLayout("30.6px");
    renderGame();
    const more = document.querySelector<HTMLElement>(".field-badges .cf-kw-more");
    // #6896: the +n is a button (a press opens its list), named by what it folds.
    expect(more?.tagName).toBe("BUTTON");
    expect(more?.getAttribute("aria-label")).toContain("Rush");
    expect(more?.getAttribute("aria-label")).toContain("Can't Defend");
    cleanup();
    stubLayout("60px");
    renderGame();
    const marks = [...document.querySelectorAll(".field-badges .keyword-icon")];
    expect(marks).toHaveLength(2);
    for (const mark of marks) {
      expect(mark.getAttribute("role")).toBe("img");
      expect(mark.getAttribute("aria-label")).toBeTruthy();
    }
  });

  it("#6894 a numbered chip and the +n fold read in the reader's digits while data-n stays machine-raw", () => {
    restore = stubPhonePortrait(true);
    const numbered = baseView({
      you: emptySide("p1", {
        units: [
          unit("p1", {
            instanceId: "b1",
            defId: "classicplus-076-1",
            keywords: [{ kind: "Lucky", n: 3 }, { kind: "Rush" }, { kind: "Can't Defend" }, { kind: "Lifesteal" }],
          }),
          null,
          null,
          null,
          null,
        ],
      }),
      opponent: emptySide("p2", { hand: { count: 0 } }),
    });
    const restoreDigits = writeArabicDigits();
    try {
      render(
        <CatalogContext.Provider value={lookup}>
          <Game view={numbered} legal={[]} onAction={() => undefined} />
        </CatalogContext.Provider>,
      );
      const lucky = document.querySelector('.field-badges [data-keyword="Lucky"]');
      expect(lucky?.getAttribute("data-n")).toBe("3");
      expect(lucky?.textContent).toContain(arabicDigits(3));
      expect(document.querySelector(".field-badges .cf-kw-more")?.textContent).toBe(`+${arabicDigits(2)}`);
    } finally {
      restoreDigits();
    }
  });

  it("the control still reports its press as the card's own Activate action", () => {
    restore = stubPhonePortrait(true);
    renderGame();
    const control = document.querySelector<HTMLElement>('.field-badges [data-testid="activate-b1"]');
    expect(control, "the control keeps its test id").not.toBeNull();
    expect(control?.getAttribute("data-activate-for")).toBe("b1");
  });

  it("a DEF unit's stack has no transform of its own while the card keeps its turn", () => {
    restore = stubPhonePortrait(true);
    renderGame("DEF");
    const card = el("card-b1");
    expect(card.style.transform).toBe("rotate(90deg) scale(var(--def-scale, 1))");
    const badges = card.parentElement?.querySelector<HTMLElement>(":scope > .field-badges");
    expect(badges, "the stack is there in DEF").not.toBeNull();
    expect(badges?.style.transform ?? "").toBe("");
    expect(badges?.closest('[data-position="DEF"]'), "no DEF card above it to turn it").toBeNull();
  });

  it("a unit with no mark to draw (only Taunt, drawn as a frame) gets no stack", () => {
    restore = stubPhonePortrait(true);
    renderGame();
    expect(el("card-t1").parentElement?.querySelector(".field-badges")).toBeNull();
  });

  it("a face-up card in the backrow stands its Activate control the same way", () => {
    restore = stubPhonePortrait(true);
    renderGame();
    const card = el("card-fs1");
    const badges = card.parentElement?.querySelector(":scope > .field-badges");
    expect(badges?.querySelector(".activate-control")).not.toBeNull();
    expect(card.querySelector(".activate-controls")).toBeNull();
  });

  it("off a phone portrait layout the control and the marks stay on the face and there is no stack", () => {
    restore = stubPhonePortrait(false);
    renderGame();
    const card = el("card-b1");
    expect(card.parentElement?.querySelector(".field-badges")).toBeNull();
    expect(card.querySelector(".activate-controls .activate-control")).not.toBeNull();
    expect(card.querySelectorAll(".keywords .keyword-icon")).toHaveLength(2);
    expect(el("card-fs1").querySelector(".activate-controls .activate-control")).not.toBeNull();
  });

  it("a card with no `onField` (a hand card) keeps both on its face even on a phone", () => {
    restore = stubPhonePortrait(true);
    const base = view();
    const hand = [{ instanceId: "h1", defId: "core-002", radiant: false, cost: 1 }];
    render(
      <CatalogContext.Provider value={lookup}>
        <Game view={{ ...base, you: { ...base.you, hand } }} legal={[]} onAction={() => undefined} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId("hand-card-h1").parentElement?.querySelector(".field-badges")).toBeNull();
  });
});

/**
 * jsdom has no layout: `maxHeight` is the stack's room above the name plate (board.css), and the control is 16px tall, a
 * mark 12px, and the gap 2px, as on a phone. The stack's marks are laid out one under the other.
 */
function stubLayout(maxHeight: string): void {
  // #8557: the stack's head cost chip measures like a mark, so it folds before any mark does.
  const marks = (element: Element): Element[] => [...(element.closest(".field-badges")?.querySelectorAll(".activate-control, .keyword, .cf-kw-more, .field-cost") ?? [])];
  const heightOf = (element: Element): number =>
    element.matches(".activate-control") ? 16 : element.matches(".keyword, .cf-kw-more, .field-cost") ? 12 : 0;
  const computed = window.getComputedStyle.bind(window);
  vi.spyOn(window, "getComputedStyle").mockImplementation((element: Element, pseudo?: string | null) =>
    element.classList.contains("field-badges") ? ({ maxHeight } as CSSStyleDeclaration) : computed(element, pseudo),
  );
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
    return heightOf(this);
  });
  vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
    const before = marks(this).indexOf(this);
    return marks(this)
      .slice(0, Math.max(before, 0))
      .reduce((top, mark) => top + heightOf(mark) + 2, 0);
  });
}

describe("#3257 the marks that do not fit above the name plate fold into the +n", () => {
  const keywordsOf = (): string[] => [...document.querySelectorAll(".field-badges .keyword-icon")].map((mark) => mark.getAttribute("data-keyword") ?? "");
  const more = (): HTMLElement | null => document.querySelector<HTMLElement>(".field-badges .cf-kw-more");

  it("every mark is drawn when the stack has the room", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderGame();
    // R4747000: the face's fixed line order.
    expect(keywordsOf()).toEqual(["Can't Defend", "Rush"]);
    expect(more(), "nothing folded").toBeNull();
  });

  it("a stack with room for the control and one mark only draws the +n", () => {
    restore = stubPhonePortrait(true);
    stubLayout("30.6px");
    renderGame();
    expect(keywordsOf(), "no named mark: the +n alone took the row under the control").toEqual([]);
    expect(more()?.textContent).toBe("+2");
    expect(more()?.getAttribute("title")).toContain("Rush");
    expect(document.querySelector(".field-badges .activate-control"), "the control stays").not.toBeNull();
  });

  it("a stack with no room for a second item keeps the Activate control and the +n, and draws no named mark", () => {
    restore = stubPhonePortrait(true);
    stubLayout("10px");
    renderGame();
    expect(keywordsOf()).toEqual([]);
    expect(more()?.textContent, "the +n is never dropped while a mark is to be drawn").toBe("+2");
    expect(more()?.getAttribute("title")).toContain("Rush");
    expect(document.querySelector(".field-badges .activate-control"), "the control stays").not.toBeNull();
  });
});

describe("#3315 a DEF unit's keywords never vanish from the board", () => {
  // The unit `b1`'s own stack: the face-up backrow card `fs1` has a control stack of its own.
  const stack = (): HTMLElement | null => el("card-b1").parentElement?.querySelector<HTMLElement>(":scope > .field-badges") ?? null;
  const keywordsOf = (): string[] => [...(stack()?.querySelectorAll(".keyword-icon") ?? [])].map((mark) => mark.getAttribute("data-keyword") ?? "");
  const more = (): HTMLElement | null => stack()?.querySelector<HTMLElement>(".cf-kw-more") ?? null;

  it("a DEF unit with Activate, over a band shorter than the control, keeps the control and a +n for both marks", () => {
    restore = stubPhonePortrait(true);
    stubLayout("3.7px");
    renderGame("DEF");
    expect(keywordsOf(), "no named mark fits").toEqual([]);
    expect(stack()?.querySelector(".activate-control"), "the control stays").not.toBeNull();
    expect(more()?.textContent).toBe("+2");
    expect(more()?.getAttribute("title")).toContain("Rush");
    expect(more()?.getAttribute("title")).toContain("Can't Defend");
  });

  it("a DEF unit with no Activate, over a band shorter than one mark, keeps the +n for both marks", () => {
    restore = stubPhonePortrait(true);
    stubLayout("3.7px");
    renderGame("DEF", false);
    expect(stack(), "the stack is still there").not.toBeNull();
    expect(stack()?.querySelector(".activate-control"), "no ability, no control").toBeNull();
    expect(keywordsOf()).toEqual([]);
    expect(more()?.textContent).toBe("+2");
    expect(more()?.getAttribute("title")).toContain("Rush");
    expect(more()?.getAttribute("title")).toContain("Can't Defend");
  });
});

describe("#6896 the phone stack's +n opens the keywords it folds", () => {
  const more = (): HTMLElement => document.querySelector<HTMLElement>(".field-badges .cf-kw-more")!;

  it("R4747000 a tap opens a bubble naming the folded keywords in the face's order, and a tap elsewhere closes it", () => {
    restore = stubPhonePortrait(true);
    // No room for a named mark: both keywords fold, so the bubble holds the stack's rest, not the face's fold.
    stubLayout("10px");
    renderGame();
    expect(screen.queryByTestId("folded-keywords-full")).toBeNull();
    fireEvent.click(more());
    const bubble = screen.getByTestId("folded-keywords-full");
    expect(bubble.textContent).toBe(more().getAttribute("title"));
    // #8557: the folded cost reads first, ahead of the keywords in the face's order.
    expect(bubble.textContent).toMatch(/^\(.+\) Cost.+Can't Defend.+Rush$/);
    expect(more().getAttribute("aria-expanded")).toBe("true");
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId("folded-keywords-full")).toBeNull();
  });

  it("a tap or a key on the +n, or a tap on its bubble, takes no card action", () => {
    restore = stubPhonePortrait(true);
    stubLayout("10px");
    const onAction = vi.fn();
    renderGame("ATK", true, onAction);
    fireEvent.click(more());
    fireEvent.keyDown(more(), { key: "Enter" });
    fireEvent.keyDown(more(), { key: " " });
    fireEvent.click(screen.getByTestId("folded-keywords-full"));
    expect(onAction).not.toHaveBeenCalled();
  });
});

describe("#8557 the stack carries the unit's cost while its gem steps aside", () => {
  const gemOf = (id: string): HTMLElement | null => el(id).querySelector(".cost-gem");
  const chip = (): HTMLElement | null => document.querySelector<HTMLElement>(".field-badges .field-cost");
  const more = (): HTMLElement | null => document.querySelector<HTMLElement>(".field-badges .cf-kw-more");

  it("an unmarked phone field unit keeps the face gem and gets no stack", () => {
    restore = stubPhonePortrait(true);
    renderGame();
    // `t1` wears only Taunt, drawn as a frame: nothing stands in its zone's corner (b1's stack nearby still carries its own chip).
    expect(el("card-t1").parentElement?.querySelector(".field-badges")).toBeNull();
    expect(el("card-t1").parentElement?.querySelector(".field-cost")).toBeNull();
    expect(gemOf("card-t1")?.getAttribute("data-cost")).toBe("3");
  });

  it("a marked phone field unit shows its cost in the stack, as the face's gem does", () => {
    restore = stubPhonePortrait(true);
    renderGame();
    const gem = gemOf("card-b1");
    const cost = chip();
    expect(gem, "the face gem stays in the DOM; board.css hides it").not.toBeNull();
    expect(cost, "the stack carries the cost").not.toBeNull();
    expect(cost?.textContent).toBe(gem?.textContent);
    expect(cost?.getAttribute("data-cost")).toBe(gem?.getAttribute("data-cost"));
    expect(cost?.getAttribute("data-tone")).toBe(gem?.getAttribute("data-tone"));
    // The chip stands at the head of the stack, above the Activate control.
    expect(cost?.parentElement?.firstElementChild).toBe(cost);
  });

  it("the same card off phone portrait is unchanged: gem on the face, no stack chip", () => {
    restore = stubPhonePortrait(false);
    renderGame();
    expect(el("card-b1").parentElement?.querySelector(".field-badges")).toBeNull();
    expect(chip()).toBeNull();
    expect(gemOf("card-b1")?.getAttribute("data-cost")).toBe("3");
  });

  it("a DEF unit with no room folds cost into the +n, naming it ahead of the marks", () => {
    restore = stubPhonePortrait(true);
    stubLayout("3.7px");
    renderGame("DEF");
    expect([...document.querySelectorAll(".field-badges .keyword-icon")]).toHaveLength(0);
    expect(chip(), "no room: the chip folds").toBeNull();
    expect(document.querySelector(".field-badges .activate-control"), "the control stays").not.toBeNull();
    // The count stays the keywords' own: cost folds into the words, not the number.
    expect(more()?.textContent).toBe("+2");
    const gem = gemOf("card-b1");
    expect(more()?.getAttribute("title")).toBe(`(${gem?.textContent}) Cost, Can't Defend, Rush`);
  });

  it("a marked ATK unit with room for its marks but not its cost folds one mark so the +n carries the cost", () => {
    restore = stubPhonePortrait(true);
    // The control and both marks fit (44px) but the head chip does not (58px): the chip folds, and one
    // mark folds with it so the +n exists to carry the cost words. The count stays the keywords' own.
    stubLayout("50px");
    renderGame();
    const stack = el("card-b1").parentElement?.querySelector<HTMLElement>(":scope > .field-badges");
    expect(stack?.querySelector(".field-cost"), "no room for the chip: it folds").toBeNull();
    expect([...(stack?.querySelectorAll(".keyword-icon") ?? [])].map((mark) => mark.getAttribute("data-keyword"))).toEqual([
      "Can't Defend",
    ]);
    const folded = stack?.querySelector<HTMLElement>(".cf-kw-more");
    expect(folded?.textContent).toBe("+1");
    const gem = gemOf("card-b1");
    expect(folded?.getAttribute("title")).toBe(`(${gem?.textContent}) Cost, Rush`);
  });

  it("a unit with an Activate control but no mark keeps its cost chip: no +n exists to fold into", () => {
    restore = stubPhonePortrait(true);
    stubLayout("3.7px");
    const controlOnly = baseView({
      you: emptySide("p1", {
        units: [unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [{ kind: "Taunt" }], activations: [PING] }), null, null, null, null],
      }),
      opponent: emptySide("p2", { hand: { count: 0 } }),
    });
    render(
      <CatalogContext.Provider value={lookup}>
        <Game view={controlOnly} legal={[]} onAction={() => undefined} />
      </CatalogContext.Provider>,
    );
    const stack = el("card-b1").parentElement?.querySelector<HTMLElement>(":scope > .field-badges");
    expect(stack, "the control still draws a stack").not.toBeNull();
    const gem = gemOf("card-b1");
    const cost = stack?.querySelector<HTMLElement>(".field-cost");
    expect(cost, "nothing carries a fold: the chip stays").not.toBeNull();
    expect(cost?.textContent).toBe(gem?.textContent);
    expect(cost?.getAttribute("data-cost")).toBe(gem?.getAttribute("data-cost"));
    expect(stack?.querySelector(".cf-kw-more"), "no folded mark, no +n").toBeNull();
  });

  it("the opponent's marked unit reads its own cost the same way", () => {
    restore = stubPhonePortrait(true);
    const view = baseView({
      you: emptySide("p1"),
      opponent: emptySide("p2", {
        hand: { count: 0 },
        units: [
          unit("p2", {
            instanceId: "e1",
            defId: "classicplus-076-1",
            keywords: [{ kind: "Rush" }, { kind: "Can't Defend" }],
            activations: [PING],
          }),
          null,
          null,
          null,
          null,
        ],
      }),
    });
    render(
      <CatalogContext.Provider value={lookup}>
        <Game view={view} legal={[]} onAction={() => undefined} />
      </CatalogContext.Provider>,
    );
    const gem = gemOf("card-e1");
    const cost = el("card-e1").parentElement?.querySelector<HTMLElement>(":scope > .field-badges .field-cost");
    expect(cost?.textContent).toBe(gem?.textContent);
    expect(cost?.getAttribute("data-cost")).toBe(gem?.getAttribute("data-cost"));
  });
});

describe("R8394000 a phone's field badges draw the Death and Durability icons apart from the chips", () => {
  function renderMarks(units: PlayerView["you"]["units"], backrow: PlayerView["you"]["backrow"] = [null, null, null, null, null]): void {
    render(
      <CatalogContext.Provider value={lookup}>
        <Game view={baseView({ you: emptySide("p1", { units, backrow }), opponent: emptySide("p2", { hand: { count: 0 } }) })} legal={[]} onAction={() => undefined} />
      </CatalogContext.Provider>,
    );
  }
  const THREE = [{ kind: "Rush" }, { kind: "Lifesteal" }, { kind: "Windfury" }] as const;
  const marksOf = (): HTMLElement | null => document.querySelector<HTMLElement>(".field-badges > .board-marks");

  it("R8394000 three keywords, Durability and a Death ability: three chips, no +n, both icons outside the chips", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderMarks([
      unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [...THREE, { kind: "Durability", n: 3 }], hasDeath: true }),
      null,
      null,
      null,
      null,
    ]);
    expect([...document.querySelectorAll(".field-badges .keyword-icon")].map((mark) => mark.getAttribute("data-keyword")).sort()).toEqual(["Lifesteal", "Rush", "Windfury"]);
    expect(document.querySelector(".field-badges .cf-kw-more")).toBeNull();
    expect(marksOf()?.querySelector('[data-mark="death"]')?.getAttribute("aria-label")).toBe("Death");
    expect(marksOf()?.querySelector('[data-mark="durability"]')?.getAttribute("aria-label")).toBe("Durability 3");
    expect(marksOf()?.querySelector(".keyword")).toBeNull();
    // The face draws neither: the phone draws both off it.
    expect(el("card-b1").querySelector(".board-marks")).toBeNull();
  });

  it("R8394000 the icons add nothing to the fold: a short stack folds the same marks with or without them", () => {
    restore = stubPhonePortrait(true);
    stubLayout("30.6px");
    renderMarks([unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [...THREE], hasDeath: true }), null, null, null, null]);
    const folded = document.querySelector(".field-badges .cf-kw-more")?.getAttribute("aria-label");
    const drawn = document.querySelectorAll(".field-badges .keyword-icon").length;
    expect(marksOf()?.querySelector('[data-mark="death"]')).not.toBeNull();
    cleanup();
    stubLayout("30.6px");
    renderMarks([unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [...THREE] }), null, null, null, null]);
    expect(document.querySelector(".field-badges .cf-kw-more")?.getAttribute("aria-label")).toBe(folded);
    expect(document.querySelectorAll(".field-badges .keyword-icon")).toHaveLength(drawn);
  });

  it("R8394000 a unit with only a Death ability, and a face-up backrow card with only Durability, still draw their icon", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderMarks(
      [unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [], hasDeath: true }), null, null, null, null],
      [faceUpBackrow("p1", { instanceId: "fs1", defId: "classic-020", keywords: [{ kind: "Durability", n: 2 }] }), null, null, null, null],
    );
    expect(el("card-b1").parentElement?.querySelector(':scope > .field-badges [data-mark="death"]')).not.toBeNull();
    const backrow = el("card-fs1").parentElement?.querySelector<HTMLElement>(':scope > .field-badges [data-mark="durability"]');
    expect(backrow?.getAttribute("data-n")).toBe("2");
    expect(el("card-fs1").querySelector(".board-marks")).toBeNull();
  });
});

describe("R8394000 a phone's field badges draw the Death and Durability icons apart from the chips", () => {
  function renderMarks(units: PlayerView["you"]["units"], backrow: PlayerView["you"]["backrow"] = [null, null, null, null, null]): void {
    render(
      <CatalogContext.Provider value={lookup}>
        <Game view={baseView({ you: emptySide("p1", { units, backrow }), opponent: emptySide("p2", { hand: { count: 0 } }) })} legal={[]} onAction={() => undefined} />
      </CatalogContext.Provider>,
    );
  }
  const THREE = [{ kind: "Rush" }, { kind: "Lifesteal" }, { kind: "Windfury" }] as const;
  const marksOf = (): HTMLElement | null => document.querySelector<HTMLElement>(".field-badges > .board-marks");

  it("R8394000 three keywords, Durability and a Death ability: three chips, no +n, both icons outside the chips", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderMarks([
      unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [...THREE, { kind: "Durability", n: 3 }], hasDeath: true }),
      null,
      null,
      null,
      null,
    ]);
    expect([...document.querySelectorAll(".field-badges .keyword-icon")].map((mark) => mark.getAttribute("data-keyword")).sort()).toEqual(["Lifesteal", "Rush", "Windfury"]);
    expect(document.querySelector(".field-badges .cf-kw-more")).toBeNull();
    expect(marksOf()?.querySelector('[data-mark="death"]')?.getAttribute("aria-label")).toBe("Death");
    expect(marksOf()?.querySelector('[data-mark="durability"]')?.getAttribute("aria-label")).toBe("Durability 3");
    expect(marksOf()?.querySelector(".keyword")).toBeNull();
    // The face draws neither: the phone draws both off it.
    expect(el("card-b1").querySelector(".board-marks")).toBeNull();
  });

  it("R8394000 the icons add nothing to the fold: a short stack folds the same marks with or without them", () => {
    restore = stubPhonePortrait(true);
    stubLayout("30.6px");
    renderMarks([unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [...THREE], hasDeath: true }), null, null, null, null]);
    const folded = document.querySelector(".field-badges .cf-kw-more")?.getAttribute("aria-label");
    const drawn = document.querySelectorAll(".field-badges .keyword-icon").length;
    expect(marksOf()?.querySelector('[data-mark="death"]')).not.toBeNull();
    cleanup();
    stubLayout("30.6px");
    renderMarks([unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [...THREE] }), null, null, null, null]);
    expect(document.querySelector(".field-badges .cf-kw-more")?.getAttribute("aria-label")).toBe(folded);
    expect(document.querySelectorAll(".field-badges .keyword-icon")).toHaveLength(drawn);
  });

  it("R8394000 a unit with only a Death ability, and a face-up backrow card with only Durability, still draw their icon", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderMarks(
      [unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [], hasDeath: true }), null, null, null, null],
      [faceUpBackrow("p1", { instanceId: "fs1", defId: "classic-020", keywords: [{ kind: "Durability", n: 2 }] }), null, null, null, null],
    );
    expect(el("card-b1").parentElement?.querySelector(':scope > .field-badges [data-mark="death"]')).not.toBeNull();
    const backrow = el("card-fs1").parentElement?.querySelector<HTMLElement>(':scope > .field-badges [data-mark="durability"]');
    expect(backrow?.getAttribute("data-n")).toBe("2");
    expect(el("card-fs1").querySelector(".board-marks")).toBeNull();
  });
});
