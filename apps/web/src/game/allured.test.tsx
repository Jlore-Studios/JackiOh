// R10176000 on the board: Stinkyscape #37 Kwzka's warning on the viewer's own hand card. The engine puts
// `alluredOnPlay: true` on the card's view and the board only draws it (CLAUDE.md rule 7).

import { readFileSync, existsSync } from "node:fs";
import { resolve } from "node:path";

import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { CardView, PlayerView } from "@jackioh/shared";

import { marksTestid } from "../cards/CardMarks.tsx";
import { CARD_SETTINGS_DEFAULTS, INSPECT_HOVER, INSPECT_NOTE, INSPECT_SHEET, closeInspect, writeCardSettings } from "../cards/index.ts";
import { LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { ALLURE_MARK_COLOR, TEMPORARY_LAST_COLOR, paletteFor } from "../cards/marks.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { testid } from "./contract.ts";
import { ALLURED_NOTE } from "./glow.ts";

afterEach(() => {
  cleanup();
  closeInspect();
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
});

const PAST_ANY_INSPECT_DELAY_MS = 2_000;

/** p1's hand: a (2) Unit Kwzka would Allure, and a (3) it would not. */
function warnedView(doomed: Partial<CardView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", {
      mana: { current: 4, max: 4 },
      hand: [
        card({ instanceId: "doomed", defId: "core-020", cost: 2, alluredOnPlay: true, ...doomed }),
        card({ instanceId: "safe", defId: "core-019", cost: 3 }),
      ],
    }),
  });
}

function sheet(name: string): string {
  for (const candidate of [`src/${name}`, `apps/web/src/${name}`]) {
    const path = resolve(process.cwd(), candidate);
    if (existsSync(path)) return readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  }
  throw new Error(`${name} not found`);
}

describe("R10176000 the Kwzka warning on a hand card", () => {
  it("R10176000 the view's flag draws the ring and badge in Allure's pink, with the words for a screen reader; a card without it has neither", () => {
    renderBoard(warnedView());

    const doomed = screen.getByTestId(testid.handCard("doomed"));
    expect(doomed.getAttribute("data-allured-on-play")).toBe("true");
    const warning = within(doomed).getByTestId(testid.allured("doomed"));
    expect(warning.style.getPropertyValue("--allured-rim")).toBe(paletteFor(ALLURE_MARK_COLOR).rim);
    const badge = warning.querySelector(".allured-warning-badge");
    expect(badge?.getAttribute("title")).toBe(ALLURED_NOTE);
    // The sparkle the field's Allure badge wears (CardMarks.tsx).
    expect(badge?.querySelector("svg.icon--spark")).not.toBeNull();
    expect(warning.querySelector(".allured-warning-sr")?.textContent).toBe(ALLURED_NOTE);
    expect(within(doomed).queryByTestId(testid.countered("doomed"))).toBeNull();

    const safe = screen.getByTestId(testid.handCard("safe"));
    expect(safe.hasAttribute("data-allured-on-play")).toBe(false);
    expect(screen.queryByTestId(testid.allured("safe"))).toBeNull();
  });

  it("R10176000 the hover preview, the touch hold and the sheet carry the note", () => {
    vi.useFakeTimers();
    renderBoard(warnedView());
    const doomed = screen.getByTestId(testid.handCard("doomed"));
    const previewNote = (): string | null => within(screen.getByTestId(INSPECT_HOVER)).getByTestId(INSPECT_NOTE).textContent;

    fireEvent.pointerEnter(doomed, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(PAST_ANY_INSPECT_DELAY_MS);
    });
    expect(previewNote()).toBe(ALLURED_NOTE);
    fireEvent.pointerLeave(doomed, { pointerType: "mouse" });

    fireEvent.pointerDown(doomed, { pointerType: "touch", clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(previewNote()).toBe(ALLURED_NOTE);
    fireEvent.pointerUp(doomed, { pointerType: "touch", clientX: 10, clientY: 10 });

    fireEvent.keyDown(doomed, { key: "i" });
    expect(within(screen.getByTestId(INSPECT_SHEET)).getByTestId(INSPECT_NOTE).textContent).toBe(ALLURED_NOTE);
  });

  it("R10176000 a marked card at its last Temporary count keeps the fuchsia aura and wears the ring above it", () => {
    renderBoard(warnedView({ keywords: [{ kind: "Temporary", n: 1 }] }));
    const doomed = screen.getByTestId(testid.handCard("doomed"));
    const aura = within(doomed).getByTestId(marksTestid("doomed"));
    const ring = within(doomed).getByTestId(testid.allured("doomed"));

    expect(aura.getAttribute("data-mark-color")).toBe(TEMPORARY_LAST_COLOR);
    // On one layer the later element is drawn above.
    expect(aura.compareDocumentPosition(ring) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    const auraLayer = Number(/\.card-marks \{[^}]*z-index: (\d+);/.exec(sheet("cards/marks.css"))?.[1]);
    const ringLayer = Number(/--z-hover: (\d+);/.exec(sheet("surfaces.css"))?.[1]);
    expect(sheet("game/allured.css")).toMatch(/\.allured-warning \{[^}]*z-index: var\(--z-hover\);/);
    expect(ringLayer).toBeGreaterThanOrEqual(auraLayer);
  });
});

describe("R10176000 allured.css", () => {
  it("R10176000 the ring takes no pointer event and never animates; the badge gives up the pointer on a card that takes none", () => {
    const css = sheet("game/allured.css");
    expect(css).toMatch(/\.allured-warning \{[^}]*border: \d+px solid var\(--allured-rim\);[^}]*pointer-events: none;/);
    expect(css).not.toMatch(/animation|transition|@keyframes/);
    expect(css).toMatch(/\.allured-warning-badge \{[^}]*pointer-events: auto;/);
    expect(css).toMatch(/:is\(\[data-animating\], \[data-fx-concealed\], \.fx-layer\) \.allured-warning-badge \{[^}]*pointer-events: none;/);
  });
});
