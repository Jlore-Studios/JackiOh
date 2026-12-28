// #4995: a GIGA card's placement highlight lights all four zones it will take, not only its
// anchor. Driven through `<Game/>` as a player drives it; every action expected is a body
// `legal` lists (CLAUDE.md rule 7). The scaffold (fake layout, render, click-to-select) is
// copied from `PromptLane.test.tsx`; the press/move/release drag scaffold from
// `src/test/ux/drag-layer.test.tsx`.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, PlayerId, PlayerView, Row } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { BOARD_MOVED_EVENT } from "../fx/anchors.ts";
import { __resetSettingsForTests } from "../settings/index.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import Board from "./Board.tsx";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { DRAG_THRESHOLD_PX } from "./drag/model.ts";
import Game from "./Game.tsx";
import { gigaFootprint, gigaTargetTestid } from "./giga.ts";
import { GIGA_HIT_MIN_PX, GIGA_PAD_GAP_PX, gigaOblongTestid, hitSlopsOf, type GigaSlop } from "./GigaPlacement.tsx";
import { LANE_PICK_OUTSET_PX, type Box } from "./LanePick.tsx";

/** The stylesheet's text, read off the file as `duos-ux.test.tsx` reads its own. */
function gigaCss(): string {
  return readFileSync(join(dirname(fileURLToPath(import.meta.url)), "gigaPlacement.css"), "utf8");
}

const lookup = lookupFromDefs(CATALOG);

const el = (id: string): HTMLElement => screen.getByTestId(id);

const playAt = (row: Row, lane: number): ActionBody => ({ type: "play", instanceId: "g1", zone: { row, lane } });

/** A GIGA unit in hand at cost 3, on an empty board. `viewer` p2 is the same board from the second seat. */
function gigaView(over: { viewer?: PlayerId } = {}): PlayerView {
  const me = over.viewer ?? "p1";
  const them: PlayerId = me === "p1" ? "p2" : "p1";
  return baseView({
    viewer: me,
    active: me,
    you: emptySide(me, {
      hand: [card({ instanceId: "g1", defId: "core-008", cost: 3, keywords: [{ kind: "GIGA" }] })],
    }),
    opponent: emptySide(them, { hand: { count: 3 } }),
  });
}

function renderGame(legal: readonly ActionBody[], view: PlayerView) {
  const onAction = vi.fn();
  const utils = render(
    <CatalogContext.Provider value={lookup}>
      <Game view={view} legal={legal} onAction={onAction} />
    </CatalogContext.Provider>,
  );
  return { ...utils, onAction };
}

// The rows of the board, top to bottom, as Board.tsx stacks them.
const ROWS = ["opponent-backrow", "opponent-units", "you-units", "you-backrow"];
const ZONE_WIDTH = 80;
const ZONE_HEIGHT = 50;
const LANE_PITCH = 100;
const ROW_PITCH = 60;

function rect(left: number, top: number, width: number, height: number): DOMRect {
  return { left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) };
}

/** jsdom has no layout: lane n's zones stand at x = 100 n + `shift.x`, each row 60 below the last. */
const shift = { x: 0, y: 0 };
function fakeLayout(): void {
  shift.x = 0;
  shift.y = 0;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const match = /^zone-(you|opponent)-(units|backrow)-(\d+)$/.exec(this.getAttribute("data-testid") ?? "");
    if (match === null) return rect(0, 0, 0, 0);
    const row = ROWS.indexOf(`${match[1] ?? ""}-${match[2] ?? ""}`);
    return rect(LANE_PITCH * Number(match[3]) + shift.x, ROW_PITCH * row + shift.y, ZONE_WIDTH, ZONE_HEIGHT);
  });
}

/**
 * The oblong's box over the 2×2 block at lane `lane` on your side, pushed out by the oblong's
 * outset. Every footprint spans your units row to your backrow and lanes L to L+1, whichever row
 * the anchor stands in.
 */
function blockBox(lane: number) {
  const out = LANE_PICK_OUTSET_PX;
  return {
    left: `${LANE_PITCH * lane - out}px`,
    top: `${ROW_PITCH * 2 - out}px`,
    width: `${ZONE_WIDTH + LANE_PITCH + 2 * out}px`,
    height: `${ZONE_HEIGHT + ROW_PITCH + 2 * out}px`,
  };
}

function blockPlaced(lane: number) {
  const box = blockBox(lane);
  return { translate: `${box.left} ${box.top}`, width: box.width, height: box.height };
}

function placedOf(node: HTMLElement) {
  return { translate: node.style.translate, width: node.style.width, height: node.style.height };
}

/** The centre of the 2×2 block's four zones at lane `lane` on your side (your units row to your backrow). */
function blockCentre(lane: number) {
  return { x: LANE_PITCH * lane + (LANE_PITCH + ZONE_WIDTH) / 2, y: ROW_PITCH * 2 + (ROW_PITCH + ZONE_HEIGHT) / 2 };
}

function padBox(id: string) {
  const { translate, width, height } = el(id).style;
  const [left, top] = translate.split(" ");
  return { left: parseFloat(left ?? ""), top: parseFloat(top ?? ""), width: parseFloat(width), height: parseFloat(height) };
}

function padCentre(id: string) {
  const box = padBox(id);
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
}

const focus = (id: string): void => {
  act(() => {
    el(id).focus();
  });
};

// The drag scaffold, copied from `src/test/ux/drag-layer.test.tsx`: jsdom's
// `elementsFromPoint` is stubbed; presses target elements and moves/releases target `window`.
const POINTER = 1;
const START = { x: 200, y: 400 };

let under: Element[] = [];

function over(...stack: Element[]): void {
  under = stack;
}

function press(target: Element): void {
  fireEvent.pointerDown(target, { pointerId: POINTER, button: 0, clientX: START.x, clientY: START.y });
}

function move(x: number, y: number): void {
  fireEvent.pointerMove(window, { pointerId: POINTER, clientX: x, clientY: y });
}

function release(x = START.x, y = START.y): void {
  fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: x, clientY: y });
}

beforeEach(() => {
  __resetSettingsForTests();
  fakeLayout();
  under = [];
  document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
});

afterEach(() => {
  cleanup();
  delete (document as Partial<Document>).elementsFromPoint;
  document.documentElement.removeAttribute("data-dragging");
  localStorage.clear();
  vi.restoreAllMocks();
  __resetSettingsForTests();
});

describe("#4995 a GIGA card's placement highlight lights all four zones it will take", () => {
  it("#4995 selecting a GIGA unit lights all four zones of each offered placement, p1 and p2", () => {
    for (const viewer of ["p1", "p2"] as const) {
      const legal = [playAt("units", 1), playAt("units", 3)];
      renderGame(legal, gigaView({ viewer }));
      fireEvent.click(el("hand-card-g1"));

      for (const lane of [1, 3]) {
        expect(placedOf(el(gigaOblongTestid("units", lane)))).toEqual(blockPlaced(lane));
      }

      // #6904: the pad carries the target; the anchors' own cells no longer glow. Covered zones stay dark and unclickable.
      for (const id of ["zone-you-units-1", "zone-you-units-3", "zone-you-units-2", "zone-you-units-4", "zone-you-backrow-1", "zone-you-backrow-2"]) {
        expect(el(id)).not.toHaveAttribute("data-glow");
        expect(el(id)).toHaveAttribute("data-legal", "false");
      }
      cleanup();
    }
  });

  it("#4995 a GIGA field spell lights its backrow footprint", () => {
    // Two anchors: a single fully-determined play sends on the click (`settle`), so only a
    // build still picking its zone keeps the selection the oblongs read.
    const legal = [playAt("backrow", 1), playAt("backrow", 2)];
    renderGame(legal, gigaView());
    fireEvent.click(el("hand-card-g1"));

    expect(placedOf(el(gigaOblongTestid("backrow", 1)))).toEqual(blockPlaced(1));
    for (const id of ["zone-you-backrow-1", "zone-you-backrow-2", "zone-you-units-1", "zone-you-units-2", "zone-you-units-3", "zone-you-backrow-3"]) {
      expect(el(id)).not.toHaveAttribute("data-glow");
    }
  });

  it("#7659 giga oblongs and pads ride translate from the sheet's origin through resize and scroll", () => {
    renderGame([playAt("units", 1), playAt("units", 3)], gigaView());
    fireEvent.click(el("hand-card-g1"));

    for (const id of [gigaOblongTestid("units", 1), gigaTargetTestid("units", 1)]) {
      expect(el(id).style.left).toBe("");
      expect(el(id).style.top).toBe("");
      expect(el(id).style.translate).not.toBe("");
    }
    expect(placedOf(el(gigaOblongTestid("units", 1)))).toEqual(blockPlaced(1));
    const css = gigaCss().replace(/\/\*[\s\S]*?\*\//g, " ");
    expect(css).toMatch(/\.giga-placement-oblong \{[^}]*left:\s*0;[^}]*top:\s*0;/);
    expect(css).toMatch(/\.giga-placement \.giga-placement-pad \{[^}]*left:\s*0;[^}]*top:\s*0;/);

    const out = LANE_PICK_OUTSET_PX;
    const movedBox = (): { translate: string; width: string; height: string } => ({
      translate: `${LANE_PITCH * 1 + shift.x - out}px ${ROW_PITCH * 2 + shift.y - out}px`,
      width: `${ZONE_WIDTH + LANE_PITCH + 2 * out}px`,
      height: `${ZONE_HEIGHT + ROW_PITCH + 2 * out}px`,
    });
    const padTracks = (): void => {
      const centre = padCentre(gigaTargetTestid("units", 1));
      const want = blockCentre(1);
      expect(Math.abs(centre.x - (want.x + shift.x))).toBeLessThanOrEqual(1);
      expect(Math.abs(centre.y - (want.y + shift.y))).toBeLessThanOrEqual(1);
    };
    shift.x = 11;
    shift.y = 5;
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    expect(placedOf(el(gigaOblongTestid("units", 1)))).toEqual(movedBox());
    padTracks();
    shift.x = -7;
    shift.y = 3;
    act(() => {
      el("zone-you-units-1").dispatchEvent(new Event("scroll"));
    });
    expect(placedOf(el(gigaOblongTestid("units", 1)))).toEqual(movedBox());
    padTracks();
  });

  it("#8058 GIGA pads follow BOARD_MOVED_EVENT with the board shake, like the bars and oblongs", () => {
    renderGame([playAt("units", 1), playAt("units", 3)], gigaView());
    fireEvent.click(el("hand-card-g1"));

    expect(placedOf(el(gigaOblongTestid("units", 1)))).toEqual(blockPlaced(1));
    const movedBox = (lane: number): { translate: string; width: string; height: string } => ({
      translate: `${LANE_PITCH * lane + shift.x - LANE_PICK_OUTSET_PX}px ${ROW_PITCH * 2 + shift.y - LANE_PICK_OUTSET_PX}px`,
      width: `${ZONE_WIDTH + LANE_PITCH + 2 * LANE_PICK_OUTSET_PX}px`,
      height: `${ZONE_HEIGHT + ROW_PITCH + 2 * LANE_PICK_OUTSET_PX}px`,
    });
    const tracksBlocks = (): void => {
      for (const lane of [1, 3]) {
        expect(placedOf(el(gigaOblongTestid("units", lane)))).toEqual(movedBox(lane));
        const centre = padCentre(gigaTargetTestid("units", lane));
        const want = blockCentre(lane);
        expect(Math.abs(centre.x - (want.x + shift.x))).toBeLessThanOrEqual(1);
        expect(Math.abs(centre.y - (want.y + shift.y))).toBeLessThanOrEqual(1);
      }
    };

    // The shake moves the board with no commit, resize or scroll: the old private follower
    // ignored it, while the shared `useBoxes` follower re-measures on it.
    shift.x = 9;
    shift.y = -4;
    act(() => {
      window.dispatchEvent(new Event(BOARD_MOVED_EVENT));
    });
    tracksBlocks();

    // A resize and a capture-phase scroll keep following too, onto the same union-and-outset
    // boxes the lane oblongs measure for the same zones.
    shift.x = -7;
    shift.y = 3;
    act(() => {
      window.dispatchEvent(new Event("resize"));
    });
    tracksBlocks();
    shift.x = 5;
    shift.y = -2;
    act(() => {
      el("zone-you-units-1").dispatchEvent(new Event("scroll"));
    });
    tracksBlocks();
  });

  it("#4995 two adjacent anchors stay readable: hover and focus of a pad isolate one block", () => {
    renderGame([playAt("units", 1), playAt("units", 2)], gigaView());
    fireEvent.click(el("hand-card-g1"));
    expect(el(gigaOblongTestid("units", 1))).toBeInTheDocument();
    expect(el(gigaOblongTestid("units", 2))).toBeInTheDocument();
    expect(el(gigaOblongTestid("units", 1))).not.toHaveAttribute("data-active");

    fireEvent.pointerOver(el(gigaTargetTestid("units", 2)));
    expect(el(gigaOblongTestid("units", 2))).toHaveAttribute("data-active", "true");
    expect(el(gigaOblongTestid("units", 1))).toHaveAttribute("data-dim", "true");
    expect(el(gigaOblongTestid("units", 2))).not.toHaveAttribute("data-dim");

    // The pointer is elsewhere now, so the keyboard focus isolates the other block instead.
    fireEvent.pointerOver(el("zone-you-units-5"));
    focus(gigaTargetTestid("units", 1));
    expect(el(gigaOblongTestid("units", 1))).toHaveAttribute("data-active", "true");
    expect(el(gigaOblongTestid("units", 2))).toHaveAttribute("data-dim", "true");
  });

  it("#4995 a non-GIGA card's placement glow is unchanged", () => {
    const view = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-008", cost: 3 })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    const legal: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } },
    ];
    renderGame(legal, view);
    fireEvent.click(el("hand-card-h1"));

    expect(screen.queryByTestId("giga-placement")).toBeNull();
    expect(document.querySelector(".giga-placement-oblong")).toBeNull();
    expect(el("zone-you-units-3")).toHaveAttribute("data-glow", "ready");
    expect(el("zone-you-units-4")).toHaveAttribute("data-glow", "ready");
  });

  it("#4995 the pad takes the click and the oblong takes none", () => {
    const legal = [playAt("units", 1), playAt("units", 3)];
    const { onAction } = renderGame(legal, gigaView());
    fireEvent.click(el("hand-card-g1"));

    const oblong = el(gigaOblongTestid("units", 1));
    fireEvent.click(oblong);
    expect(onAction).not.toHaveBeenCalled();

    expect(oblong).not.toHaveAttribute("tabindex");
    expect(oblong.getAttribute("role")).not.toBe("button");
    expect(gigaCss()).toContain("pointer-events: none");
  });

  it("#4995 dragging a GIGA card over a pad pads its whole 2x2 block", () => {
    const legal = [playAt("units", 1), playAt("units", 3)];
    const { onAction } = renderGame(legal, gigaView());

    over(el("hand-card-g1"));
    press(el("hand-card-g1"));
    move(START.x, START.y - DRAG_THRESHOLD_PX);
    expect(el("drag-layer")).toHaveAttribute("data-kind", "play");

    over(el(gigaTargetTestid("units", 1)));
    move(120, 150);
    const reticle = el("drag-reticle");
    expect(reticle).toHaveAttribute("data-target", gigaTargetTestid("units", 1));
    expect(reticle).toHaveAttribute("data-shape", "pad");
    // The four-zone union, with no outset: lanes 1-2 (x 100-280), your units to backrow (y 120-230).
    expect(reticle.style.width).toBe("180px");
    expect(reticle.style.height).toBe("110px");

    release(120, 150);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(legal[0]);
  });

  it("#4995 a printed GIGA keyword counts with no live override", () => {
    // S+ #106 Spectre prints GIGA on both faces; the hand card carries no live `keywords` field.
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "g1", defId: "stinkyscapeplus-106", radiant: false, cost: 12 })],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    const hand = view.you.hand;
    expect(Array.isArray(hand) && hand[0] !== undefined && !("keywords" in hand[0])).toBe(true);

    // Two anchors, as above: a single fully-determined play would send on the click.
    renderGame([playAt("units", 1), playAt("units", 3)], view);
    fireEvent.click(el("hand-card-g1"));
    expect(placedOf(el(gigaOblongTestid("units", 1)))).toEqual(blockPlaced(1));
  });

  it("#6904 selecting a GIGA unit draws a pad centred on the midpoint of its four zones, p1 and p2", () => {
    for (const viewer of ["p1", "p2"] as const) {
      renderGame([playAt("units", 1), playAt("units", 3)], gigaView({ viewer }));
      fireEvent.click(el("hand-card-g1"));

      for (const lane of [1, 3]) {
        const id = gigaTargetTestid("units", lane);
        const centre = padCentre(id);
        const want = blockCentre(lane);
        expect(Math.abs(centre.x - want.x)).toBeLessThanOrEqual(1);
        expect(Math.abs(centre.y - want.y)).toBeLessThanOrEqual(1);
        const box = padBox(id);
        expect(box.width).toBeLessThanOrEqual(ZONE_WIDTH - GIGA_PAD_GAP_PX);
        expect(box.height).toBeLessThanOrEqual(ZONE_WIDTH - GIGA_PAD_GAP_PX);
      }
      cleanup();
    }
  });

  it("#6904 a GIGA field spell draws its pad at the midpoint of its backrow footprint", () => {
    renderGame([playAt("backrow", 1), playAt("backrow", 2)], gigaView());
    fireEvent.click(el("hand-card-g1"));

    for (const lane of [1, 2]) {
      const centre = padCentre(gigaTargetTestid("backrow", lane));
      const want = blockCentre(lane);
      expect(Math.abs(centre.x - want.x)).toBeLessThanOrEqual(1);
      expect(Math.abs(centre.y - want.y)).toBeLessThanOrEqual(1);
    }
  });

  it("#6904 clicking a pad plays the card at its anchor", () => {
    const legal = [playAt("units", 1), playAt("units", 3)];
    const { onAction } = renderGame(legal, gigaView());
    fireEvent.click(el("hand-card-g1"));

    fireEvent.click(el(gigaTargetTestid("units", 3)));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(legal[1]);
  });

  it("#6904 dropping a dragged GIGA card on a pad plays it at its anchor", () => {
    const legal = [playAt("units", 1), playAt("units", 3)];
    const { onAction } = renderGame(legal, gigaView());

    over(el("hand-card-g1"));
    press(el("hand-card-g1"));
    move(START.x, START.y - DRAG_THRESHOLD_PX);

    // The anchor's own cell takes no drop for a GIGA card.
    over(el("zone-you-units-3"));
    move(320, 150);
    release(320, 150);
    expect(onAction).not.toHaveBeenCalled();

    over(el("hand-card-g1"));
    press(el("hand-card-g1"));
    move(START.x, START.y - DRAG_THRESHOLD_PX);
    over(el(gigaTargetTestid("units", 3)));
    move(320, 150);
    release(320, 150);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(legal[1]);
  });

  it("#6904 two adjacent anchors give two pads that do not overlap; hover or focus of each activates only its own oblong", () => {
    renderGame([playAt("units", 1), playAt("units", 2)], gigaView());
    fireEvent.click(el("hand-card-g1"));

    const one = padBox(gigaTargetTestid("units", 1));
    const two = padBox(gigaTargetTestid("units", 2));
    expect(one.left + one.width).toBeLessThan(two.left);

    for (const [lane, other] of [
      [1, 2],
      [2, 1],
    ] as const) {
      fireEvent.pointerOver(el(gigaTargetTestid("units", lane)));
      expect(el(gigaOblongTestid("units", lane))).toHaveAttribute("data-active", "true");
      expect(el(gigaOblongTestid("units", other))).not.toHaveAttribute("data-active");
      expect(el(gigaOblongTestid("units", other))).toHaveAttribute("data-dim", "true");
      fireEvent.pointerOver(el("zone-you-units-5"));
    }

    fireEvent.pointerOver(el("zone-you-units-5"));
    focus(gigaTargetTestid("units", 2));
    expect(el(gigaOblongTestid("units", 2))).toHaveAttribute("data-active", "true");
    expect(el(gigaOblongTestid("units", 1))).not.toHaveAttribute("data-active");
  });

  it("#6904 anchor cells of a selected GIGA card show no ready glow and take no click; a non-GIGA card's glow, click and drop are unchanged", () => {
    const legal = [playAt("units", 1), playAt("units", 3)];
    const { onAction } = renderGame(legal, gigaView());
    fireEvent.click(el("hand-card-g1"));
    for (const id of ["zone-you-units-1", "zone-you-units-3"]) {
      expect(el(id)).not.toHaveAttribute("data-glow");
      expect(el(id)).toHaveAttribute("data-legal", "false");
      expect(el(id)).not.toHaveAttribute("tabindex");
      fireEvent.click(el(id));
    }
    expect(onAction).not.toHaveBeenCalled();
    cleanup();

    const view = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-008", cost: 3 })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    const plain: ActionBody[] = [
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } },
    ];
    const second = renderGame(plain, view);
    fireEvent.click(el("hand-card-h1"));
    expect(el("zone-you-units-3")).toHaveAttribute("data-glow", "ready");
    fireEvent.click(el("zone-you-units-4"));
    expect(second.onAction).toHaveBeenCalledWith(plain[1]);
    cleanup();

    const third = renderGame(plain, view);
    over(el("hand-card-h1"));
    press(el("hand-card-h1"));
    move(START.x, START.y - DRAG_THRESHOLD_PX);
    over(el("zone-you-units-3"));
    move(320, 150);
    release(320, 150);
    expect(third.onAction).toHaveBeenCalledWith(plain[0]);
  });

  it("#6904 the pad is focusable, named, and Enter and Space play it", async () => {
    const legal = [playAt("units", 1), playAt("units", 3)];
    const { onAction } = renderGame(legal, gigaView());
    fireEvent.click(el("hand-card-g1"));

    const pad = screen.getByRole("button", { name: "GIGA placement: units lanes 1 and 2" });
    expect(pad).toBe(el(gigaTargetTestid("units", 1)));
    expect(pad.tagName).toBe("BUTTON");
    focus(gigaTargetTestid("units", 1));
    expect(pad).toHaveFocus();

    const user = userEvent.setup();
    await user.keyboard("{Enter}");
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenLastCalledWith(legal[0]);

    fireEvent.click(el("hand-card-g1"));
    focus(gigaTargetTestid("units", 3));
    await user.keyboard(" ");
    expect(onAction).toHaveBeenCalledTimes(2);
    expect(onAction).toHaveBeenLastCalledWith(legal[1]);
  });
});

describe("R9762003 a wide GIGA's landing is its whole side", () => {
  const LANES = 5;

  /** `gigaView`'s hand card, wide too, as the engine marks it. */
  const wideView = (): PlayerView =>
    baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "g1", defId: "vainglorious-071", cost: 2, keywords: [{ kind: "GIGA" }], wide: true })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });

  it("R9762003 its one placement is drawn over all ten zones, its pad at their midpoint", () => {
    const anchor = new Set(["zone-you-units-1"]);
    const highlight = { selected: new Set(["hand-card-g1"]), legal: anchor, glow: anchor };
    render(
      <CatalogContext.Provider value={lookup}>
        <Board view={wideView()} highlight={highlight} />
      </CatalogContext.Provider>,
    );
    const out = LANE_PICK_OUTSET_PX;
    const width = LANE_PITCH * (LANES - 1) + ZONE_WIDTH;
    expect(placedOf(el(gigaOblongTestid("units", 1)))).toEqual({
      ...blockPlaced(1),
      width: `${width + 2 * out}px`,
    });
    expect(padCentre(gigaTargetTestid("units", 1))).toEqual({ x: LANE_PITCH + width / 2, y: blockCentre(1).y });
    expect(screen.getByRole("button", { name: "GIGA placement: units lanes 1 to 5" })).toBe(el(gigaTargetTestid("units", 1)));
  });

  it("R9762003 dragged over its pad, its reticle spans the whole side and the drop plays it", () => {
    const legal = [playAt("units", 1)];
    const { onAction } = renderGame(legal, wideView());
    over(el("hand-card-g1"));
    press(el("hand-card-g1"));
    move(START.x, START.y - DRAG_THRESHOLD_PX);
    over(el(gigaTargetTestid("units", 1)));
    move(340, 175);
    const reticle = el("drag-reticle");
    expect(reticle).toHaveAttribute("data-shape", "pad");
    expect(reticle.style.width).toBe(`${LANE_PITCH * (LANES - 1) + ZONE_WIDTH}px`);
    expect(reticle.style.height).toBe(`${ROW_PITCH + ZONE_HEIGHT}px`);
    release(340, 175);
    expect(onAction).toHaveBeenCalledExactlyOnceWith(legal[0]);
  });
});

describe("#7074 a phone finger lands GIGA placements where it meant", () => {
  /** A pad box as a pad's inline style writes it: a `side` square at (`left`, `top`). */
  const padAt = (left: number, top: number, side: number): Box => ({ left, top, width: side, height: side });

  /** The hit box a pad plus its slop takes, as `hitBox` in `e2e/support/hitAreas.ts` unions them. */
  const hitOf = (pad: Box, slop: GigaSlop): { left: number; top: number; right: number; bottom: number } => ({
    left: pad.left - slop.left,
    top: pad.top - slop.top,
    right: pad.left + pad.width + slop.right,
    bottom: pad.top + pad.height + slop.bottom,
  });

  const inHit = (hit: { left: number; top: number; right: number; bottom: number }, x: number, y: number): boolean =>
    x >= hit.left && x <= hit.right && y >= hit.top && y <= hit.bottom;

  /** The sheet with block comments cut, as `breakpoints.test.ts` reads every sheet. */
  const code = (): string => gigaCss().replace(/\/\*[\s\S]*?\*\//g, " ");

  /** The three-part phone/coarse/short-landscape media the slop rule lives in. */
  const SLOP_MEDIA = "(pointer: coarse), (max-width: 600px), (orientation: landscape) and (max-height: 500px)";

  /** The body of the `@media` rule for `prelude`, through its matching close brace. */
  function mediaBody(css: string, prelude: string): string {
    const at = css.indexOf(`@media ${prelude} {`);
    expect(at, prelude).toBeGreaterThanOrEqual(0);
    let depth = 0;
    for (let i = css.indexOf("{", at); i < css.length; i++) {
      if (css[i] === "{") depth++;
      else if (css[i] === "}") {
        depth--;
        if (depth === 0) return css.slice(at, i + 1);
      }
    }
    throw new Error(`unclosed @media ${prelude}`);
  }

  it("#7074 phone portrait pads take a 44px hit box and the sheet draws it under the phone media", () => {
    // Portrait-like: 36px zones leave 24px pads (side minus GIGA_PAD_GAP_PX) on a 48px lane pitch.
    const pads = new Map([
      ["units:1", padAt(0, 0, 24)],
      ["units:2", padAt(48, 0, 24)],
    ]);
    const slops = hitSlopsOf(pads);
    // The 44px box fits beside the neighbour (midpoint 36 clears center + 22), so no clip.
    expect(slops.get("units:1")).toEqual({ top: 10, right: 10, bottom: 10, left: 10 });
    for (const [key, pad] of pads) {
      const hit = hitOf(pad, slops.get(key) as GigaSlop);
      expect(hit.right - hit.left).toBeGreaterThanOrEqual(GIGA_HIT_MIN_PX);
      expect(hit.bottom - hit.top).toBeGreaterThanOrEqual(GIGA_HIT_MIN_PX);
    }

    const body = mediaBody(code(), SLOP_MEDIA);
    expect(body).toContain(".giga-placement .giga-placement-pad::before");
    expect(body).toContain("var(--hit-min)");
    for (const side of ["top", "right", "bottom", "left"]) expect(body).toContain(`--giga-slop-${side}`);
  });

  it("#7074 short-landscape pads take a 44px hit box under the short media", () => {
    // Landscape-like: 40px tall zones leave 28px pads.
    const pads = new Map([
      ["units:1", padAt(0, 0, 28)],
      ["units:2", padAt(48, 0, 28)],
    ]);
    const slops = hitSlopsOf(pads);
    expect(slops.get("units:2")).toEqual({ top: 8, right: 8, bottom: 8, left: 8 });
    for (const [key, pad] of pads) {
      const hit = hitOf(pad, slops.get(key) as GigaSlop);
      expect(hit.right - hit.left).toBeGreaterThanOrEqual(GIGA_HIT_MIN_PX);
      expect(hit.bottom - hit.top).toBeGreaterThanOrEqual(GIGA_HIT_MIN_PX);
    }
    expect(mediaBody(code(), SLOP_MEDIA)).toContain("(orientation: landscape) and (max-height: 500px)");
  });

  it("#7074 adjacent slops meet at the midpoint and never overlap, so a tap lands on its nearer pad", () => {
    // Tight lanes: 20px pads on a 40px pitch, where full 44px boxes would overlap.
    const a = padAt(0, 0, 20);
    const b = padAt(40, 0, 20);
    const slops = hitSlopsOf(
      new Map([
        ["units:1", a],
        ["units:2", b],
      ]),
    );
    const hitA = hitOf(a, slops.get("units:1") as GigaSlop);
    const hitB = hitOf(b, slops.get("units:2") as GigaSlop);
    // The split is the midpoint of the own boxes, as R2122000's probe splits it.
    expect(hitA.right).toBe((a.left + a.width + b.left) / 2);
    expect(hitB.left).toBe((a.left + a.width + b.left) / 2);
    // Neither hit covers the other's shown box.
    expect(hitA.right).toBeLessThanOrEqual(b.left);
    expect(hitB.left).toBeGreaterThanOrEqual(a.left + a.width);
    // Routing takes the topmost element at the point and slops never overlap, so a point in the
    // slop nearer A is A's placement alone, never B's.
    expect(inHit(hitA, 25, 10)).toBe(true);
    expect(inHit(hitB, 25, 10)).toBe(false);
    expect(inHit(hitB, 35, 10)).toBe(true);
    expect(inHit(hitA, 35, 10)).toBe(false);
  });

  it("#7074 coincident midpoints keep full reach and stay stable, and both rows take the same zones", () => {
    // `(units, L)` and `(backrow, L)` footprints cover the same four zones, so their pads coincide.
    const cells = (anchor: { row: Row; lane: number }): string[] =>
      gigaFootprint(anchor).map((cell) => `${cell.row}:${cell.lane}`).sort();
    expect(cells({ row: "backrow", lane: 2 })).toEqual(cells({ row: "units", lane: 2 }));
    const pads = new Map([
      ["units:2", padAt(0, 0, 20)],
      ["backrow:2", padAt(0, 0, 20)],
    ]);
    // Overlapping own boxes are no neighbours (as `hitAreaProblems` reads them), so both keep
    // their full reach and the stable anchor order puts one on top, deterministically.
    expect(hitSlopsOf(pads).get("units:2")).toEqual({ top: 12, right: 12, bottom: 12, left: 12 });
    expect(hitSlopsOf(pads)).toEqual(hitSlopsOf(pads));
    expect(hitSlopsOf(pads)).toEqual(hitSlopsOf(new Map([...pads])));
  });

  it("#7074 desktop pads are unchanged: the slop lives only in the phone media and big pads take none", () => {
    // Desktop-sized pads (68px off 80px zones) already clear the floor, so the vars collapse to zero.
    const slops = hitSlopsOf(new Map([["units:1", padAt(100, 200, 68)]]));
    expect(slops.get("units:1")).toEqual({ top: 0, right: 0, bottom: 0, left: 0 });
    // The sheet draws no `::before` outside the slop media, and no pad rule sizes the disc by minimum.
    const css = code();
    expect(css.replace(mediaBody(css, SLOP_MEDIA), "")).not.toContain("::before");
    expect(css).not.toMatch(/\.giga-placement-pad[^{]*\{[^}]*min-(width|height)/);
  });

  /** #7093: a phone-sized layout, 36px zones on a 48px lane pitch, so each pad is 24px. */
  function phoneLayout(): void {
    const zone = 36;
    const pitch = 48;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const match = /^zone-(you|opponent)-(units|backrow)-(\d+)$/.exec(this.getAttribute("data-testid") ?? "");
      if (match === null) return rect(0, 0, 0, 0);
      const row = ROWS.indexOf(`${match[1] ?? ""}-${match[2] ?? ""}`);
      return rect(pitch * Number(match[3]), ROW_PITCH * row, zone, zone);
    });
  }

  const SIDES = ["top", "right", "bottom", "left"] as const;

  it("#7093 a rendered pad is given the slop of its measured box", () => {
    phoneLayout();
    renderGame([playAt("units", 1), playAt("units", 2)], gigaView());
    fireEvent.click(el("hand-card-g1"));

    const lanes = [1, 2];
    const ids = lanes.map((lane) => gigaTargetTestid("units", lane));
    const boxes = new Map(ids.map((id, i) => [`units:${lanes[i] ?? 0}`, padBox(id)] as const));
    const want = hitSlopsOf(boxes);
    for (const [i, id] of ids.entries()) {
      expect(padBox(id).width).toBe(24);
      const slop = want.get(`units:${lanes[i] ?? 0}`) as GigaSlop;
      const style = el(id).style;
      for (const side of SIDES) {
        expect(style.getPropertyValue(`--giga-slop-${side}`), `${id} ${side}`).toBe(`${slop[side]}px`);
      }
      // A 24px pad needs slop on its free sides, so the vars are not all zero.
      expect(slop.top).toBeGreaterThan(0);
      expect(slop.left + slop.right).toBeGreaterThan(0);
    }
  });

  it("#7093 the sheet's insets add the pad's border, so a measured slop reaches the full hit box", () => {
    const css = code();
    expect(css).toMatch(/\.giga-placement \.giga-placement-pad \{[^}]*border:\s*var\(--giga-pad-border\) solid/);
    const declared = /--giga-pad-border:\s*([\d.]+)px/.exec(css);
    expect(declared).not.toBeNull();
    const border = Number(declared?.[1]);
    expect(border).toBeGreaterThan(0);

    const body = mediaBody(css, SLOP_MEDIA);
    for (const side of SIDES) {
      const inset = new RegExp(`\\n\\s*${side}:([^;]*);`).exec(body)?.[1] ?? "";
      expect(inset, side).toContain(`--giga-slop-${side}`);
      expect(inset, side).toContain("var(--giga-pad-border)");
    }

    // The pad is `box-sizing: border-box` and the `::before` is placed from the padding edge: its
    // side is the padding box plus both insets (slop + border), which must reach the hit minimum.
    const side = 24;
    const lone = hitSlopsOf(new Map([["units:1", { left: 0, top: 0, width: side, height: side }]]));
    const slop = (lone.get("units:1") as GigaSlop).left;
    expect(slop).toBe(10);
    const hit = side - 2 * border + 2 * (slop + border);
    expect(hit).toBe(GIGA_HIT_MIN_PX);
  });
});
