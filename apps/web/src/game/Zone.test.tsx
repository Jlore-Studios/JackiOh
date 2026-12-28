// B3.1 rule 6, R383, R64: what a held zone's icon says it is held for. #2015: a zone the player
// cannot pick is a disabled group that fires nothing (the page's tap highlight is highlight.test.ts's,
// #3260).

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { PlayerView, Row } from "@jackioh/shared";

import { CHINESE } from "../cards/chinese.ts";
import { baseView, emptySide, unit } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { testid, type Highlight, type Side } from "./contract.ts";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import Zone from "./Zone.tsx";

afterEach(() => {
  cleanup();
});

const lookup = lookupFromDefs(CATALOG);

const NONE = [false, false, false, false, false];
const HELD_LANE_2 = { units: NONE, backrow: [false, true, false, false, false] };

/** Frostspatula, an animated card standing in a unit zone whose home is backrow lane 2. */
function animated(owner: "p1" | "p2") {
  return unit(owner, {
    instanceId: `spatula-${owner}`,
    defId: "classicplus-012-8",
    attack: 10,
    maxHealth: 3,
    health: 3,
    keywords: [{ kind: "Rush" }],
    animated: { home: 2 },
  });
}

function heldTitle(view: PlayerView, side: Side, row: Row, lane: number): string | null {
  render(
    <CatalogContext.Provider value={lookup}>
      <Zone view={view} side={side} row={row} lane={lane} />
    </CatalogContext.Provider>,
  );
  return screen.getByTestId(testid.zone(side, row, lane)).querySelector(".reserved-icon")?.getAttribute("title") ?? null;
}

describe("B3.1 rule 6, R64: a held zone's icon says what it is held for", () => {
  it("R383 your held backrow zone names the animated card that goes back to it", () => {
    const view = baseView({ you: emptySide("p1", { units: [animated("p1"), null, null, null, null], reserved: HELD_LANE_2 }) });
    expect(heldTitle(view, "you", "backrow", 2)).toBe("Held for Frostspatula to return");
  });

  it("R383 the opponent's held backrow zone names their animated card the same way", () => {
    const view = baseView({
      opponent: emptySide("p2", { hand: { count: 4 }, units: [animated("p2"), null, null, null, null], reserved: HELD_LANE_2 }),
    });
    expect(heldTitle(view, "opponent", "backrow", 2)).toBe("Held for Frostspatula to return");
  });

  it("R64 a held zone no animated card goes back to keeps the Reborn wording", () => {
    // (a) A unit zone is never a home.
    const unitZone = baseView({
      you: emptySide("p1", {
        units: [animated("p1"), null, null, null, null],
        reserved: { units: [false, true, false, false, false], backrow: NONE },
      }),
    });
    expect(heldTitle(unitZone, "you", "units", 2)).toBe("Held for a Reborn Unit");
    cleanup();

    // (b) The animated card's home is a different lane.
    const otherLane = baseView({
      you: emptySide("p1", {
        units: [animated("p1"), null, null, null, null],
        reserved: { units: NONE, backrow: [false, false, true, false, false] },
      }),
    });
    expect(heldTitle(otherLane, "you", "backrow", 3)).toBe("Held for a Reborn Unit");
    cleanup();

    // (c) An animated card on the other seat does not name this seat's zone.
    const otherSeat = baseView({
      you: emptySide("p1", { reserved: HELD_LANE_2 }),
      opponent: emptySide("p2", { hand: { count: 4 }, units: [animated("p2"), null, null, null, null] }),
    });
    expect(heldTitle(otherSeat, "you", "backrow", 2)).toBe("Held for a Reborn Unit");
  });
});

function renderZone(highlight: Highlight): { zone: HTMLElement; onClick: ReturnType<typeof vi.fn> } {
  const onClick = vi.fn();
  render(
    <CatalogContext.Provider value={lookup}>
      <Zone view={baseView()} side="you" row="units" lane={1} highlight={highlight} onClick={onClick} />
    </CatalogContext.Provider>,
  );
  return { zone: screen.getByTestId(testid.zone("you", "units", 1)), onClick };
}

describe("#2015 a zone the player cannot pick draws no tap feedback", () => {
  it("#2015 an empty zone the player cannot pick is a disabled group that fires nothing", () => {
    const { zone, onClick } = renderZone({ legal: new Set(), selected: new Set() });
    expect(zone.getAttribute("data-legal")).toBe("false");
    expect(zone.getAttribute("aria-disabled")).toBe("true");
    expect(zone.getAttribute("role")).toBe("group");
    expect(zone.hasAttribute("tabindex")).toBe(false);

    fireEvent.click(zone);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("#6894 the zone's accessible name reads the lane in the reader's digits while data stays machine-raw", () => {
    const restore = writeArabicDigits();
    try {
      const { zone } = renderZone({ legal: new Set(), selected: new Set() });
      expect(zone.getAttribute("data-lane")).toBe("1");
      expect(zone.getAttribute("aria-label")).toBe(`Your Units, lane ${arabicDigits(1)}`);
    } finally {
      restore();
    }
  });

  it("#2015 an empty zone the player may pick keeps its button role and its click", () => {
    const { zone, onClick } = renderZone({ legal: new Set([testid.zone("you", "units", 1)]), selected: new Set() });
    expect(zone.getAttribute("data-legal")).toBe("true");
    expect(zone.getAttribute("role")).toBe("button");
    expect(zone.getAttribute("tabindex")).toBe("0");
    expect(zone.hasAttribute("aria-disabled")).toBe(false);

    fireEvent.click(zone);
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(onClick).toHaveBeenCalledWith({ on: "zone", side: "you", row: "units", lane: 1 });
  });
});

describe("#6988 the reserved lock opens its held-for text on a tap", () => {
  it("#6988 the reserved lock opens its held-for text, and the zone still takes the click", () => {
    const view = baseView({ you: emptySide("p1", { reserved: HELD_LANE_2 }) });
    const onClick = vi.fn();
    const zoneId = testid.zone("you", "backrow", 2);
    render(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="you" row="backrow" lane={2} highlight={{ legal: new Set([zoneId]), selected: new Set() }} onClick={onClick} />
      </CatalogContext.Provider>,
    );
    const zone = screen.getByTestId(zoneId);
    const lock = must(zone.querySelector<HTMLElement>(".reserved-icon"), "the lock");
    expect(lock).not.toHaveAttribute("tabindex");
    expect(lock).toHaveAttribute("title", "Held for a Reborn Unit");
    fireEvent.click(lock);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent("Held for a Reborn Unit");
    // The tap reaches the zone's own click as it did.
    expect(onClick).toHaveBeenCalledTimes(1);
    fireEvent.pointerDown(zone);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });
});

describe("#6896 a key on a unit's +n fold is the fold's, not the zone's", () => {
  it("#6896 Enter and Space on the +n of a unit in a zone the player may pick neither pick it nor cancel the button's click", () => {
    const onClick = vi.fn();
    const id = testid.zone("you", "units", 1);
    const keywords = [{ kind: "Rush" }, { kind: "Charge" }, { kind: "Taunt" }, { kind: "Can't Defend" }, { kind: "Lifesteal" }] as const;
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "k1", defId: "classicplus-076-1", keywords: [...keywords] }), null, null, null, null] }),
    });
    render(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="you" row="units" lane={1} highlight={{ legal: new Set([id]), selected: new Set() }} onClick={onClick} />
      </CatalogContext.Provider>,
    );
    const more = document.querySelector<HTMLElement>(".cf-kw-more");
    expect(more).not.toBeNull();
    for (const key of ["Enter", " "]) {
      // `fireEvent` returns false when a handler called `preventDefault`, which would cancel the button's click.
      expect(fireEvent.keyDown(more as HTMLElement, { key })).toBe(true);
    }
    expect(onClick).not.toHaveBeenCalled();
  });
});

describe("R7770008 a tripwire across a row is drawn on each of its zones", () => {
  it("R7770008 a wired row's zones carry the tripwire, and the other row's do not", () => {
    const view = baseView({ opponent: emptySide("p2", { hand: { count: 4 }, tripwires: ["units"] }) });
    render(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="opponent" row="units" lane={3} />
        <Zone view={view} side="opponent" row="backrow" lane={3} />
      </CatalogContext.Provider>,
    );
    const wired = screen.getByTestId(testid.zone("opponent", "units", 3));
    expect(wired.getAttribute("data-tripwire")).toBe("true");
    expect(wired.querySelector(".tripwire")).not.toBeNull();
    expect(screen.getByTestId(testid.zone("opponent", "backrow", 3)).getAttribute("data-tripwire")).toBeNull();
  });
});

describe("R7770010 R7770011 a lane sigil and a bulwark are drawn on their zones", () => {
  it("R7770010 a sigil marks every zone of its lane, either seat's", () => {
    const view = baseView({ you: emptySide("p1", { laneSigils: [{ lane: 2, damage: 4, heal: 4, turnsLeft: 3 }] }) });
    render(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="opponent" row="units" lane={2} />
        <Zone view={view} side="you" row="backrow" lane={2} />
        <Zone view={view} side="you" row="units" lane={3} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(testid.zone("opponent", "units", 2)).getAttribute("data-sigil")).toBe("true");
    expect(screen.getByTestId(testid.zone("you", "backrow", 2)).getAttribute("data-sigil")).toBe("true");
    expect(screen.getByTestId(testid.zone("you", "units", 3)).getAttribute("data-sigil")).toBeNull();
  });

  it("R7770011 R8846000 a bulwark marks the zones it covers, on either side", () => {
    const zones = [
      { player: "p1" as const, row: "units" as const, lane: 4 },
      { player: "p2" as const, row: "units" as const, lane: 3 },
    ];
    const view = baseView({ you: emptySide("p1", { bulwarks: [{ anchorId: "lyra", turnsLeft: 3, zones }] }) });
    render(
      <CatalogContext.Provider value={lookup}>
        <Zone view={view} side="you" row="units" lane={4} />
        <Zone view={view} side="you" row="units" lane={3} />
        <Zone view={view} side="you" row="backrow" lane={4} />
        <Zone view={view} side="opponent" row="units" lane={3} />
        <Zone view={view} side="opponent" row="units" lane={4} />
      </CatalogContext.Provider>,
    );
    const marked = (side: "you" | "opponent", row: "units" | "backrow", lane: number) =>
      screen.getByTestId(testid.zone(side, row, lane)).getAttribute("data-bulwark");
    expect(marked("you", "units", 4)).toBe("true");
    expect(marked("you", "units", 3)).toBeNull();
    expect(marked("you", "backrow", 4)).toBeNull();
    expect(marked("opponent", "units", 3)).toBe("true");
    expect(marked("opponent", "units", 4)).toBeNull();
  });
});

describe("R9598000 the language of a held zone's words", () => {
  it("R9598000 R1301 the bubble marks a flagged card's name zh-CN, and an English card's not", () => {
    const chinese = CHINESE["classicplus-012-8"]?.name ?? "";
    expect(chinese).not.toBe("");
    const marked = (flagged: boolean): (string | null)[][] => {
      const held = { ...animated("p1"), ...(flagged ? { chinese: true as const } : {}) };
      const view = baseView({ you: emptySide("p1", { units: [held, null, null, null, null], reserved: HELD_LANE_2 }) });
      expect(heldTitle(view, "you", "backrow", 2)).toBe(`Held for ${flagged ? chinese : "Frostspatula"} to return`);
      fireEvent.click(must(document.querySelector<HTMLElement>(".reserved-icon"), "the lock"));
      const parts = [...screen.getByTestId(BADGE_BUBBLE_TESTID).querySelectorAll("[lang]")].map((part) => [part.getAttribute("lang"), part.textContent]);
      cleanup();
      return parts;
    };
    expect(marked(true)).toEqual([["zh-CN", chinese]]);
    expect(marked(false)).toEqual([]);
  });
});
