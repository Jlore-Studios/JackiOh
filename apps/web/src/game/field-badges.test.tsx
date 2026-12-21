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
import { readSheet } from "../test/setup.ts";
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
 * mark (and #8557's cost chip, sized as one) 12px, and the gap 2px, as on a phone. The stack's items are laid out one under the other.
 */
function stubLayout(maxHeight: string): void {
  const marks = (element: Element): Element[] => [
    ...(element.closest(".field-badges")?.querySelectorAll(".activate-control, .keyword, .cf-kw-more, .field-cost") ?? []),
  ];
  const heightOf = (element: Element): number => (element.matches(".activate-control") ? 16 : element.matches(".keyword, .cf-kw-more, .field-cost") ? 12 : 0);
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
    // #8557: the cost chip yielded first and leads the +n, counted in it.
    expect(more()?.textContent).toBe("+3");
    expect(more()?.getAttribute("title")).toContain("Rush");
    expect(document.querySelector(".field-badges .activate-control"), "the control stays").not.toBeNull();
  });

  it("a stack with no room for a second item keeps the Activate control and the +n, and draws no named mark", () => {
    restore = stubPhonePortrait(true);
    stubLayout("10px");
    renderGame();
    expect(keywordsOf()).toEqual([]);
    expect(more()?.textContent, "the +n is never dropped while a mark is to be drawn; #8557: the cost is counted in it").toBe("+3");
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
    expect(more()?.textContent, "#8557: both marks and the cost").toBe("+3");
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
    expect(more()?.textContent, "#8557: both marks and the cost").toBe("+3");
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
    // #8557: the cost the chip would show leads, as R4747000's line starts with the cost.
    expect(bubble.textContent).toMatch(/^\(\d+\) Cost, Can't Defend.+Rush$/);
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

describe("#8557 a marked phone unit keeps its cost readable, as a chip of its zone-corner stack", () => {
  const zoneOf = (id: string): HTMLElement => el(id).parentElement as HTMLElement;
  const chipOf = (id: string): HTMLElement | null => zoneOf(id).querySelector<HTMLElement>(":scope > .field-badges .field-cost");
  const gemOf = (id: string): HTMLElement | null => el(id).querySelector<HTMLElement>(".cost-gem");
  const moreOf = (id: string): HTMLElement | null => zoneOf(id).querySelector<HTMLElement>(":scope > .field-badges .cf-kw-more");
  function renderUnits(you: PlayerView["you"]["units"], opponent: PlayerView["opponent"]["units"] = [null, null, null, null, null]): void {
    render(
      <CatalogContext.Provider value={lookup}>
        <Game
          view={baseView({ you: emptySide("p1", { units: you }), opponent: emptySide("p2", { units: opponent, hand: { count: 0 } }) })}
          legal={[]}
          onAction={() => undefined}
        />
      </CatalogContext.Provider>,
    );
  }

  it("#8557 an unmarked phone unit keeps its face gem and gets no chip", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderGame();
    expect(zoneOf("card-t1").querySelector(".field-badges"), "only Taunt, drawn as a frame: no stack").toBeNull();
    expect(zoneOf("card-t1").querySelector(".field-cost")).toBeNull();
    expect(gemOf("card-t1"), "the face keeps its gem").not.toBeNull();
  });

  it("#8557 a marked phone unit's stack carries its cost after the marks", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderGame();
    const chip = chipOf("card-b1");
    const gem = gemOf("card-b1");
    expect(chip, "the stack carries the cost").not.toBeNull();
    expect(gem, "the face's gem is still drawn, for board.css to hide").not.toBeNull();
    if (chip === null || gem === null) return;
    // The gem's own number, value and tone, and R432's noun form for its name.
    expect(chip.textContent).toBe(gem.textContent);
    expect(chip.getAttribute("data-cost")).toBe(gem.getAttribute("data-cost"));
    expect(chip.getAttribute("data-tone")).toBe(gem.getAttribute("data-tone"));
    expect(chip.getAttribute("role")).toBe("img");
    expect(chip.getAttribute("aria-label")).toBe(`(${gem.textContent ?? ""}) Cost`);
    expect(chip.hasAttribute("title"), "no hover title: the number is printed").toBe(false);
    // Not one of what hides the gem: the chip takes no `.keyword` or `.cost-gem` class.
    expect(chip.matches(".keyword, .cost-gem, .cf-kw-more, .activate-control")).toBe(false);
    // The control, the marks in the face's order, then the cost: every item above it stands where it did before #8557.
    const order = [...zoneOf("card-b1").querySelectorAll(":scope > .field-badges :is(.activate-control, .keyword-icon, .field-cost, .cf-kw-more)")].map(
      (item) => (item.matches(".activate-control") ? "control" : item.matches(".field-cost") ? "cost" : item.getAttribute("data-keyword")),
    );
    expect(order).toEqual(["control", "Can't Defend", "Rush", "cost"]);
  });

  it("#8557 the chip stands before the face's own +n, which stays the stack's last item", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderUnits([
      unit("p1", { instanceId: "b1", defId: "classicplus-076-1", keywords: [{ kind: "Rush" }, { kind: "Can't Defend" }, { kind: "Lifesteal" }, { kind: "Windfury" }, { kind: "Poisonous" }] }),
      null,
      null,
      null,
      null,
    ]);
    const more = moreOf("card-b1");
    expect(more, "the face's cap folds some marks").not.toBeNull();
    expect(chipOf("card-b1")?.nextElementSibling, "the +n comes right after the chip").toBe(more);
    expect(more?.nextElementSibling ?? null).toBeNull();
    expect(more?.getAttribute("title"), "a cost that stands is not also counted in the +n").not.toContain("Cost");
  });

  it("#8557 off phone portrait the face gem stays and there is no chip", () => {
    restore = stubPhonePortrait(false);
    renderGame();
    expect(document.querySelector(".field-cost")).toBeNull();
    expect(gemOf("card-b1")).not.toBeNull();
    expect(zoneOf("card-b1").querySelector(".field-badges")).toBeNull();
  });

  it("#8557 the chip is drawn exactly where board.css hides the face gem", () => {
    // The selector list of #3257's hide rule, read from the sheet so the two never drift apart.
    const list = /\.board \.zone:has\(>\s*\.field-badges (:is\([^)]*\))\)\s*>\s*\.card \.cost-gem\s*\{/.exec(readSheet("src/game/board.css"))?.[1];
    expect(list, "board.css hides the gem under the stack").toBeDefined();
    if (list === undefined) return;
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderUnits([
      unit("p1", { instanceId: "c1", defId: "classicplus-076-1", keywords: [], activations: [PING] }),
      unit("p1", { instanceId: "k1", defId: "classicplus-076-1", keywords: [{ kind: "Rush" }] }),
      // R8394000: the Death icon alone keeps the gem, so it gets no chip.
      unit("p1", { instanceId: "d1", defId: "classicplus-076-1", keywords: [], hasDeath: true }),
      unit("p1", { instanceId: "t1", keywords: [{ kind: "Taunt" }] }),
      null,
    ]);
    const hidden = (id: string): boolean => zoneOf(id).querySelector(`:scope > .field-badges ${list}`) !== null;
    const expected: Record<string, boolean> = { "card-c1": true, "card-k1": true, "card-d1": false, "card-t1": false };
    for (const [id, hides] of Object.entries(expected)) {
      expect(hidden(id), `${id}: board.css hides its gem`).toBe(hides);
      expect(chipOf(id) !== null, `${id}: its stack carries the cost`).toBe(hides);
    }
    expect(zoneOf("card-d1").querySelector(':scope > .field-badges [data-mark="death"]'), "the icon is still drawn").not.toBeNull();
  });

  it("#8557 a DEF unit whose marks fold carries its cost in the +n", () => {
    restore = stubPhonePortrait(true);
    stubLayout("3.7px");
    renderGame("DEF");
    const zone = zoneOf("card-b1");
    expect(zone.querySelector(":scope > .field-badges .activate-control"), "the control stays").not.toBeNull();
    expect(zone.querySelectorAll(":scope > .field-badges .keyword-icon")).toHaveLength(0);
    expect(chipOf("card-b1"), "no chip over the turned card").toBeNull();
    const more = moreOf("card-b1");
    expect(more?.textContent, "the cost and both marks").toBe("+3");
    const cost = gemOf("card-b1")?.textContent ?? "";
    // The cost first (R4747000's line starts with it), then the keywords in the face's order.
    expect(more?.getAttribute("title")).toBe(`(${cost}) Cost, Can't Defend, Rush`);
    expect(more?.getAttribute("aria-label")).toBe(more?.getAttribute("title"));
  });

  it("#8557 a control-only DEF unit drops the chip rather than push the control down", () => {
    restore = stubPhonePortrait(true);
    stubLayout("3.7px");
    renderUnits([unit("p1", { instanceId: "c1", defId: "classicplus-076-1", position: "DEF", keywords: [], activations: [PING] }), null, null, null, null]);
    const stack = zoneOf("card-c1").querySelector<HTMLElement>(":scope > .field-badges");
    expect(stack?.querySelector(".activate-control"), "the control stays").not.toBeNull();
    expect(chipOf("card-c1")).toBeNull();
    expect(moreOf("card-c1"), "no +1 for the cost alone").toBeNull();
    expect(stack?.querySelectorAll(".activate-control, .keyword, .cf-kw-more, .field-cost")).toHaveLength(1);
  });

  it("#8557 a stack whose marks all fit but its cost does not drops the chip and folds no mark for it", () => {
    restore = stubPhonePortrait(true);
    // The control and both marks are 44px; the chip would end at 58px.
    stubLayout("50px");
    renderGame();
    expect(chipOf("card-b1")).toBeNull();
    expect(moreOf("card-b1"), "no +1 for the cost alone").toBeNull();
    expect([...zoneOf("card-b1").querySelectorAll(":scope > .field-badges .keyword-icon")].map((mark) => mark.getAttribute("data-keyword"))).toEqual([
      "Can't Defend",
      "Rush",
    ]);
  });

  it("#8557 the opponent's marked unit carries its chip too", () => {
    restore = stubPhonePortrait(true);
    stubLayout("60px");
    renderUnits(
      [null, null, null, null, null],
      [unit("p2", { instanceId: "o1", defId: "classicplus-076-1", keywords: [{ kind: "Rush" }, { kind: "Can't Defend" }] }), null, null, null, null],
    );
    const chip = chipOf("card-o1");
    expect(chip).not.toBeNull();
    expect(chip?.textContent).toBe(gemOf("card-o1")?.textContent);
  });
});
