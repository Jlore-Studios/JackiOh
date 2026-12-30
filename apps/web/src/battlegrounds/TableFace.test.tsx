// #10444: on a phone held upright a table portrait's keyword chips and marks stand in the corner
// beside the face (TableBadges.tsx), as a field card's do; everywhere else they stay on the face.
// The phone is `stubPhonePortrait`: jsdom has no media queries.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { BgCardView } from "@jackioh/run";

import type { FaceModel } from "../cards/index.ts";
import { keywordChips } from "../cards/MinionFace.tsx";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import { stubPhonePortrait } from "../test/phoneBar.ts";
import { BgCard } from "./BgCard.tsx";
import TableBadges from "./TableBadges.tsx";
import { TableFace } from "./TableFace.tsx";
import { bgFace } from "./face.ts";
import { BattlegroundsContext } from "./store.ts";
import { card, shopView, testStore } from "./test/fixtures.ts";

const TRAINER = "bg-personal-trainer";

/** Four chips and Durability: past the face's own cap, so the badge folds, like the face does. */
const MANY = [{ kind: "Rush" }, { kind: "Lifesteal" }, { kind: "Poisonous" }, { kind: "Windfury" }, { kind: "Durability", n: 2 }] as const;

let restore: (() => void) | null = null;

afterEach(() => {
  cleanup();
  restore?.();
  restore = null;
  vi.restoreAllMocks();
  resetLocaleForTests();
});

const made = (id: string, changes: Parameters<typeof card>[1] = {}): BgCardView => card(id, { attack: 9, health: 9, ...changes });

/** A lane portrait, as the shop and the warband draw it: the table face with its price. */
function showLane(unit: BgCardView, onPick: () => void = () => undefined): void {
  const store = testStore(shopView());
  render(
    <BattlegroundsContext.Provider value={store}>
      <BgCard card={unit} table sold testId="lane-portrait" onPick={onPick} />
    </BattlegroundsContext.Provider>,
  );
}

/** As a table caller draws it on phone portrait (`BgCard`, `WatchedShop`'s card, the drag ghost): the
    face hidden, the badge beside it inside the card, never inside the hidden span. */
function showTableFace(card: BgCardView, face: FaceModel): void {
  render(
    <span className="bg-card">
      <span className="bg-card__face" aria-hidden="true">
        <TableFace card={card} face={face} sold />
      </span>
      <TableBadges face={face} />
    </span>,
  );
}

/** A watched-shop portrait draws the same shared path: `TableFace`, with its price and no press. */
function showWatched(unit: BgCardView): void {
  const face = bgFace(unit);
  if (face === null) throw new Error("no face");
  showTableFace(unit, face);
}

const portrait = (): HTMLElement => screen.getByTestId("lane-portrait");
const faceOf = (root: HTMLElement): HTMLElement => root.querySelector(".cf") ?? (() => { throw new Error("no face"); })();
const badgeOf = (root: HTMLElement): HTMLElement | null => root.querySelector(":scope .table-badges");

describe("#10444 a phone's table portrait stands its keyword chips and marks beside the face", () => {
  it("a lane portrait draws no chips or marks on the face; attack, health and tier stay, the badge stands beside", () => {
    restore = stubPhonePortrait(true);
    const unit = made(TRAINER, { keywords: [...MANY] });
    showLane(unit);
    const root = portrait();
    const face = faceOf(root);
    expect(face.querySelector(".keyword-icon"), "no chips on the face").toBeNull();
    expect(face.querySelector(".board-marks"), "no marks on the face").toBeNull();
    expect(face.querySelector(".stat-attack")?.getAttribute("data-attack")).toBe("9");
    expect(face.querySelector(".stat-health")?.getAttribute("data-health")).toBe("9");
    expect(face.querySelector(".cost-gem"), "the tier stays").not.toBeNull();
    const badge = badgeOf(root);
    expect(badge, "the badge stands").not.toBeNull();
    expect(face.contains(badge), "beside the face, not inside it").toBe(false);
    expect(badge?.closest(".bg-card"), "still inside the card").toBe(root);
    expect([...(badge?.querySelectorAll(".keyword-icon") ?? [])].map((mark) => mark.getAttribute("data-keyword"))).toEqual(["Rush", "Windfury"]);
    expect(badge?.querySelector(".cf-kw-more")?.textContent).toBe("+2");
    expect(badge?.querySelector('[data-mark="durability"]')?.getAttribute("data-n")).toBe("2");
    expect(root.querySelector(".bg-price"), "the price coin stays").not.toBeNull();
    expect(root.querySelector(".bg-card__press"), "the press target stays").not.toBeNull();
  });

  it("a watched-shop portrait draws the same shared path: no marks on the face, the badge beside it", () => {
    restore = stubPhonePortrait(true);
    const unit = made(TRAINER, { keywords: [...MANY] });
    showWatched(unit);
    const face = document.querySelector(".cf") ?? (() => { throw new Error("no face"); })();
    expect(face.querySelector(".keyword-icon")).toBeNull();
    expect(face.querySelector(".board-marks")).toBeNull();
    const badge = document.querySelector(".table-badges");
    expect(badge).not.toBeNull();
    expect(face.contains(badge)).toBe(false);
    expect([...(badge?.querySelectorAll(".keyword-icon") ?? [])].map((mark) => mark.getAttribute("data-keyword"))).toEqual(["Rush", "Windfury"]);
    expect(badge?.querySelector('[data-mark="durability"]')).not.toBeNull();
  });

  it("a backrow portrait moves its mark to the badge the same way", () => {
    restore = stubPhonePortrait(true);
    const backrow = made("bg-mana-well");
    const base = bgFace(backrow);
    if (base === null) throw new Error("no face");
    expect(base.type, "the card branch").not.toBe("Unit");
    // No entry of the pool names Durability, so the face wears a gained one, as a Unit's would:
    // what matters here is the branch's wiring, the marks off the face and into the badge.
    const face = { ...base, keywords: [{ kind: "Durability", n: 2 } as const], keywordWords: ["Durability 2"] };
    showTableFace(backrow, face);
    const drawn = document.querySelector(".cf") ?? (() => { throw new Error("no face"); })();
    expect(drawn.querySelector(".board-marks"), "no marks on the face").toBeNull();
    const badge = document.querySelector(".table-badges");
    expect(badge?.querySelector('[data-mark="durability"]')?.getAttribute("data-n"), "the mark stands beside").toBe("2");
    expect(badge?.querySelector(".keyword-icon"), "Durability draws no chip").toBeNull();
  });

  it("a portrait with nothing to draw gets no badge", () => {
    restore = stubPhonePortrait(true);
    showLane(made(TRAINER));
    expect(badgeOf(portrait()), "Taunt-less and mark-less draws nothing").toBeNull();
    expect(faceOf(portrait()).querySelector(".stat-attack")?.getAttribute("data-attack")).toBe("9");
  });

  it("the badge never widens the card and lets a press through but for the +n", () => {
    const here = dirname(fileURLToPath(import.meta.url));
    const sheet = readFileSync(join(here, "tableBadges.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");
    const body = (selector: string): string => {
      const start = sheet.indexOf(`${selector} {`);
      expect(start, selector).toBeGreaterThanOrEqual(0);
      return sheet.slice(start, sheet.indexOf("}", start)).replace(/\s+/g, " ");
    };
    // Absolutely placed in the card's own box (battlegrounds.css keeps `.bg-card` relative).
    expect(body(".table-badges")).toContain("position: absolute;");
    // Only the "+n" takes a press (cards.css gives the button its pointer back): the chips and
    // the gaps let a press through to the card, whose own press target covers it whole.
    expect(body(".table-badges")).toContain("pointer-events: none;");
    expect(body(".table-badges")).not.toContain("width");
    // Below the tier/cost gem it claims to keep clear: the corner alone would paint over the gem,
    // which sits top-left on every table face (minion: 24cqmin at 0.5cqh; small compact: 30cqw at
    // 1cqh, cards.css). jsdom draws no boxes, so the sheet's own top is what pins the clearance.
    expect(body(".table-badges")).not.toContain("inset-block-start: 2px;");
    expect(body(".table-badges")).toContain("32cqmin");
    expect(body('.bg-card[data-table="unit"] .table-badges')).toContain("22cqmin");
  });

  it("the +n takes no 44px press band: the chip alone takes the press, as on the face", () => {
    const here = dirname(fileURLToPath(import.meta.url));
    const sheet = readFileSync(join(here, "tableBadges.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");
    const start = sheet.indexOf(".table-badges button.cf-kw-more::before {");
    expect(start, "the band override").toBeGreaterThanOrEqual(0);
    const rule = sheet.slice(start, sheet.indexOf("}", start)).replace(/\s+/g, " ");
    // index.css centres a --hit-min band on every small button; on the face cards.css already opts out
    // (`content: none`), since a band over the art would take the card's own taps. The badge opts out
    // the same way: its band would span past the portrait's middle and into the lane beside it.
    expect(rule).toContain("content: none;");
  });

  it("the column stops above the name plate and wraps, and Durability rides out of the column", () => {
    const here = dirname(fileURLToPath(import.meta.url));
    const sheet = readFileSync(join(here, "tableBadges.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, " ");
    const body = (selector: string): string => {
      const start = sheet.indexOf(`${selector} {`);
      expect(start, selector).toBeGreaterThanOrEqual(0);
      return sheet.slice(start, sheet.indexOf("}", start)).replace(/\s+/g, " ");
    };
    // jsdom draws no boxes, so the sheet's own bound is what pins the clearance: the card's own height
    // less the badge's top, the stat gem and the name plate, as the face's own column bounds itself
    // (cards.css, `.cf .keywords`). What does not fit wraps into a second column over the art.
    expect(body(".table-badges")).toContain("max-height: calc(100% - (2px + 32cqmin)");
    expect(body(".table-badges")).toContain("var(--mf-stat");
    expect(body(".table-badges")).toContain("var(--mf-plate");
    expect(body(".table-badges")).toContain("flex-wrap: wrap;");
    expect(body('.bg-card[data-table="unit"] .table-badges')).toContain("max-height: calc(100% - (2px + 22cqmin)");
    expect(body('.bg-card[data-table="unit"] .table-badges')).toContain("min(30cqmin, 26cqh)");
    expect(body('.bg-card[data-table="unit"] .table-badges')).toContain("max(11cqh, 10px)");
    // Durability stands at the card's right edge halfway down, outside the column's flow and fold, as
    // the phone's stack stands it at its zone's (board.css), clear of the gems, the stats and the name.
    expect(body(".table-badges .board-marks")).toContain("position: absolute;");
  });

  it("no focusable element sits under aria-hidden; the +n stays a tab stop beside the face", () => {
    restore = stubPhonePortrait(true);
    const focusable = 'button:not([disabled]), a[href], [role="button"], [tabindex]:not([tabindex="-1"])';
    // The lane portrait: the real `BgCard`, badge beside its hidden face inside the card.
    showLane(made(TRAINER, { keywords: [...MANY] }));
    const root = portrait();
    const hidden = root.querySelector('[aria-hidden="true"]');
    expect(hidden, "the face stays hidden").not.toBeNull();
    expect(hidden?.querySelector(focusable), "nothing focusable hidden").toBeNull();
    const more = root.querySelector(".table-badges .cf-kw-more");
    expect(more?.tagName, "the +n stays a button").toBe("BUTTON");
    expect(more?.closest('[aria-hidden="true"]'), "beside the hidden face").toBeNull();
    cleanup();
    // The watched-shop portrait draws the same composition: face hidden, badge beside it.
    showWatched(made(TRAINER, { keywords: [...MANY] }));
    const watchedHidden = document.querySelector('[aria-hidden="true"]');
    expect(watchedHidden?.querySelector(focusable), "nothing focusable hidden").toBeNull();
    const watchedMore = document.querySelector(".table-badges .cf-kw-more");
    expect(watchedMore?.tagName, "the +n stays a button").toBe("BUTTON");
    expect(watchedMore?.closest('[aria-hidden="true"]'), "beside the hidden face").toBeNull();
  });
});

describe("#10444 the badge's +n opens the folded words", () => {
  const more = (): HTMLElement => document.querySelector<HTMLElement>(".table-badges .cf-kw-more") ?? (() => { throw new Error("no +n"); })();

  it("a tap opens a bubble naming the folded keywords in the face's order, and a tap elsewhere closes it", () => {
    restore = stubPhonePortrait(true);
    const unit = made(TRAINER, { keywords: [...MANY] });
    const face = bgFace(unit);
    if (face === null) throw new Error("no face");
    // The badge folds what the face would fold: the face's own cap first, the rest into the +n.
    const { shown, folded } = keywordChips(face.keywords, 0);
    expect(shown.map((keyword) => keyword.kind)).toEqual(["Rush", "Windfury"]);
    expect(folded.map((keyword) => keyword.kind)).toEqual(["Poisonous", "Lifesteal"]);
    const words = folded.map((keyword) => face.keywordWords[face.keywords.indexOf(keyword)] ?? "");
    showLane(unit);
    expect(screen.queryByTestId("folded-keywords-full")).toBeNull();
    fireEvent.click(more());
    const bubble = screen.getByTestId("folded-keywords-full");
    expect(bubble.textContent).toBe(more().getAttribute("title"));
    expect(bubble.textContent).toBe(words.join(face.keywordJoin));
    expect(more().getAttribute("aria-expanded")).toBe("true");
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId("folded-keywords-full")).toBeNull();
  });

  it("a tap or a key on the +n, or a tap on its bubble, picks no card", () => {
    restore = stubPhonePortrait(true);
    const onPick = vi.fn();
    showLane(made(TRAINER, { keywords: [...MANY] }), onPick);
    fireEvent.click(more());
    fireEvent.keyDown(more(), { key: "Enter" });
    fireEvent.keyDown(more(), { key: " " });
    fireEvent.click(screen.getByTestId("folded-keywords-full"));
    expect(onPick).not.toHaveBeenCalled();
  });
});

describe("#10444 off a phone portrait layout the chips stay on the face and there is no badge", () => {
  it("desktop draws today's tree exactly", () => {
    restore = stubPhonePortrait(false);
    showLane(made(TRAINER, { keywords: [...MANY] }));
    const root = portrait();
    expect(root.querySelector(".table-badges"), "no badge").toBeNull();
    const chips = [...root.querySelectorAll(".cf .keywords .keyword-icon")];
    // The entry's own Flexible first (R4747000's line order), which draws no chip on the field.
    expect(chips.map((chip) => chip.getAttribute("data-keyword"))).toEqual(["Flexible", "Durability", "Rush", "Windfury", "Poisonous", "Lifesteal"]);
    // The face folds past its own cap, the rest into the plain "+n" below.
    expect(chips.filter((chip) => chip.getAttribute("data-chip") !== "hidden").map((chip) => chip.getAttribute("data-keyword"))).toEqual(["Rush", "Windfury"]);
    expect(root.querySelector('.cf .board-marks [data-mark="durability"]')?.getAttribute("data-n")).toBe("2");
    expect(root.querySelector(".cf .cf-kw-more")?.tagName, "the face's fold stays a plain mark").not.toBe("BUTTON");
  });

  it("desktop draws a backrow card with no badge either", () => {
    restore = stubPhonePortrait(false);
    const backrow = made("bg-mana-well");
    const face = bgFace(backrow);
    if (face === null) throw new Error("no face");
    render(<TableFace card={backrow} face={face} sold />);
    expect(document.querySelector(".table-badges")).toBeNull();
    expect(document.querySelector(".cf"), "today's face").not.toBeNull();
  });
});
