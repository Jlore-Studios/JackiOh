// R5389000: one motion budget for every looping card decoration. The cards' glows, marks, zzz, spent marks, Divine
// Shield, face-down breath and veil, countered bubbles, Dormant seal and Mythic hand shimmer, the board heroes'
// portrait idle and the hindered crystals share motionSlots.ts's second limit, MOTION_LOOP_MAX looping animations: one
// claim per host, ranked hovered, then glowing, then the rest, newest first, held still past the limit and under Low
// graphics, reduced motion and a hidden tab. R5390000: the director's first two shed stages lower the budget, to
// MOTION_LOOP_SHED_MAX and then to none, and nothing loops from the still stage on. The running animations in a real
// browser are loop-budget.cy.tsx's.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it } from "vitest";

import type { CardView } from "@jackioh/shared";

import { resetShedForTests, setShedLevel, SHED_FACES, SHED_FULL, SHED_LOOPS, SHED_MAX, SHED_STILL } from "../fx/shed.ts";
import { hinderedCrystals } from "../fx/manaMarks.ts";
import { PORTRAIT_MOTE_COUNT, PORTRAIT_MOTE_PHASES } from "../emotes/config.ts";
import { PORTRAIT_LOOPS, PortraitArt } from "../emotes/PortraitArt.tsx";
import Card from "../game/Card.tsx";
import { cardLoops, type CardLoopsInput } from "../game/cardLoops.ts";
import { testid } from "../game/contract.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { card } from "../test/fixtures.ts";
import { resetVisibility, setReducedMotion, setVisibility } from "../test/setup.ts";
import { MOTION_LOOP_COSTS, MOTION_LOOP_MAX, MOTION_LOOP_SHED_MAX } from "./constants.ts";
import { MARK_MOTE_PHASES } from "./marks.ts";
import {
  MOTION_LOOP_KEYFRAMES,
  REST_LOOP_RANK,
  allocateLoops,
  resetMotionSlotsForTests,
  useLoopSlot,
  type LoopClaim,
  type LoopRank,
} from "./motionSlots.ts";

afterEach(() => {
  cleanup();
  resetMotionSlotsForTests();
  __resetSettingsForTests();
  localStorage.clear();
  resetVisibility();
  setReducedMotion(false);
  resetShedForTests();
});

const HOVERED: LoopRank = { hovered: true, ready: false };
const READY: LoopRank = { hovered: false, ready: true };

/** A claim whose token's description is `name`, so a failure names it. */
const claim = (name: string, rank: LoopRank, seq: number, cost: number): LoopClaim => ({ token: Symbol(name), rank, seq, cost });

const names = (moving: Set<symbol>): string[] => [...moving].map((token) => token.description ?? "").sort();

/** A host probe: `useLoopSlot`'s answer as `data-moving`. */
function Loop({ id, cost, look, rank = REST_LOOP_RANK }: { id: string; cost: number; look: string; rank?: LoopRank }): ReactElement {
  const moving = useLoopSlot(true, rank, cost, look);
  return <span data-id={id} data-moving={moving ? "on" : "held"} />;
}

/** `count` hand cards, oldest first, each glowing (the playable hand's breath). */
function glowingHand(ids: readonly string[]): ReactElement {
  const testids = ids.map((id) => testid.handCard(id));
  const glow = new Set(testids);
  return (
    <div>
      {ids.map((id, index) => (
        <Card
          key={id}
          card={HAND[index] ?? card({ instanceId: id, defId: "core-002", cost: 1 })}
          className="card-hand"
          testId={testid.handCard(id)}
          highlight={{ legal: glow, selected: new Set(), glow }}
        />
      ))}
    </div>
  );
}

const IDS = Array.from({ length: MOTION_LOOP_MAX + 3 }, (_unused, index) => `h${String(index)}`);
const HAND: readonly CardView[] = IDS.map((id) => card({ instanceId: id, defId: "core-002", cost: 1 }));

const roots = (container: HTMLElement): HTMLElement[] => [...container.querySelectorAll<HTMLElement>("[data-loop-motion]")];
const moving = (container: HTMLElement): HTMLElement[] => roots(container).filter((root) => root.getAttribute("data-loop-motion") === "on");
const held = (container: HTMLElement): HTMLElement[] => roots(container).filter((root) => root.getAttribute("data-loop-motion") === "held");

describe("R5389000 the loop budget is allocated by tier, newest first, while the costs fit", () => {
  it("R5389000 allocateLoops takes hovered, then ready, then newest claims while their costs fit", () => {
    const oldRest = claim("oldRest", REST_LOOP_RANK, 1, 1);
    const oldReady = claim("oldReady", READY, 2, 1);
    const hovered = claim("hovered", HOVERED, 3, 1);
    const newRest = claim("newRest", REST_LOOP_RANK, 4, 1);
    const newReady = claim("newReady", READY, 5, 1);
    const all = [oldRest, oldReady, hovered, newRest, newReady];
    expect(names(allocateLoops(all, 1))).toEqual(["hovered"]);
    expect(names(allocateLoops(all, 2))).toEqual(["hovered", "newReady"]);
    expect(names(allocateLoops(all, 3))).toEqual(["hovered", "newReady", "oldReady"].sort());
    expect(names(allocateLoops(all, 4))).toEqual(["hovered", "newReady", "oldReady", "newRest"].sort());
    expect(names(allocateLoops(all, 5))).toEqual(["hovered", "newReady", "oldReady", "newRest", "oldRest"].sort());
    expect(allocateLoops(all, 0).size).toBe(0);
  });

  it("R5389000 a claim too large for what is left is passed over for smaller ones", () => {
    const first = claim("first", READY, 9, 3);
    const large = claim("large", REST_LOOP_RANK, 8, 4);
    const small = claim("small", REST_LOOP_RANK, 7, 1);
    const huge = claim("huge", HOVERED, 1, 6);
    expect(names(allocateLoops([first, large, small], 5))).toEqual(["first", "small"]);
    expect(names(allocateLoops([first, large, small], 8))).toEqual(["first", "large", "small"]);
    // A hovered claim larger than the whole budget moves nothing and holds nobody back.
    expect(names(allocateLoops([huge, first, small], 5))).toEqual(["first", "small"]);
  });
});

describe("R5389000 cards claim the budget and hold still past it", () => {
  it("R5389000 a board with more glowing cards than MOTION_LOOP_MAX moves MOTION_LOOP_MAX and holds the rest", () => {
    const { container } = render(glowingHand(IDS));
    expect(roots(container)).toHaveLength(MOTION_LOOP_MAX + 3);
    expect(moving(container)).toHaveLength(MOTION_LOOP_MAX);
    // The newest claims move: the three oldest, first in the DOM, hold still.
    expect(roots(container).slice(0, 3).map((root) => root.getAttribute("data-loop-motion"))).toEqual(["held", "held", "held"]);
  });

  it("R5389000 a held card takes a freed slot in the same element", () => {
    const { container, rerender } = render(glowingHand(IDS));
    const newestHeld = roots(container)[2];
    expect(newestHeld?.getAttribute("data-loop-motion")).toBe("held");
    // The last card leaves the hand: its slot passes to the newest held card, which is not drawn anew.
    rerender(glowingHand(IDS.slice(0, -1)));
    expect(roots(container)[2]).toBe(newestHeld);
    expect(newestHeld?.getAttribute("data-loop-motion")).toBe("on");
    expect(moving(container)).toHaveLength(MOTION_LOOP_MAX);
    expect(held(container)).toHaveLength(2);
  });

  it("R5389000 the hovered card moves first", () => {
    const { container } = render(glowingHand(IDS));
    const oldest = roots(container)[0];
    if (oldest === undefined) throw new Error("no card drawn");
    expect(oldest.getAttribute("data-loop-motion")).toBe("held");
    act(() => {
      fireEvent.pointerEnter(oldest);
    });
    expect(oldest.getAttribute("data-loop-motion")).toBe("on");
    expect(moving(container)).toHaveLength(MOTION_LOOP_MAX);
    act(() => {
      fireEvent.pointerLeave(oldest);
    });
    expect(oldest.getAttribute("data-loop-motion")).toBe("held");
    // Focus ranks it first as the pointer does.
    act(() => {
      fireEvent.focusIn(oldest);
    });
    expect(oldest.getAttribute("data-loop-motion")).toBe("on");
  });

  it("R5389000 a claim whose decorations change becomes the newest in its tier", () => {
    const half = MOTION_LOOP_MAX / 2 + 1;
    const view = (oldLook: string, newRank: LoopRank = REST_LOOP_RANK): ReactElement => (
      <div>
        <Loop id="old" cost={half} look={oldLook} />
        <Loop id="new" cost={half} look="glow" rank={newRank} />
      </div>
    );
    const { container, rerender } = render(view("glow"));
    const state = (id: string): string | null => container.querySelector(`[data-id="${id}"]`)?.getAttribute("data-moving") ?? null;
    expect([state("old"), state("new")]).toEqual(["held", "on"]);
    rerender(view("glow,sick"));
    expect([state("old"), state("new")]).toEqual(["on", "held"]);
    // A change of rank alone keeps the age it has: glowing, the other ranks first; back at rest, it is the older again.
    rerender(view("glow,sick", READY));
    expect([state("old"), state("new")]).toEqual(["held", "on"]);
    rerender(view("glow,sick"));
    expect([state("old"), state("new")]).toEqual(["on", "held"]);
  });

  it("R5389000 Low graphics, both reduced-motion settings and a hidden tab hold every loop still", () => {
    const few = IDS.slice(0, 3);
    const first = render(glowingHand(few));
    expect(moving(first.container)).toHaveLength(3);
    act(() => {
      writeSettings({ lowGraphics: true });
    });
    expect(held(first.container)).toHaveLength(3);
    act(() => {
      writeSettings({ lowGraphics: false, reduceMotion: true });
    });
    expect(held(first.container)).toHaveLength(3);
    act(() => {
      writeSettings({ reduceMotion: false });
    });
    expect(moving(first.container)).toHaveLength(3);
    act(() => {
      setVisibility("hidden");
    });
    expect(held(first.container)).toHaveLength(3);
    act(() => {
      setVisibility("visible");
    });
    expect(moving(first.container)).toHaveLength(3);
    first.unmount();

    setReducedMotion(true);
    const system = render(glowingHand(few));
    expect(held(system.container)).toHaveLength(3);
  });

  it("R5389000 R5390000 at the shed's faces stage no loop moves, the hovered card's included", () => {
    const { container } = render(glowingHand(IDS.slice(0, 3)));
    expect(moving(container)).toHaveLength(3);
    act(() => {
      setShedLevel(SHED_FACES);
    });
    expect(moving(container)).toHaveLength(0);
    const first = roots(container)[0];
    if (first === undefined) throw new Error("no card drawn");
    act(() => {
      fireEvent.pointerEnter(first);
    });
    expect(moving(container)).toHaveLength(0);
    expect(held(container)).toHaveLength(3);
  });
});

describe("R5390000 the shed stages lower the loop budget", () => {
  const HOSTS = Array.from({ length: MOTION_LOOP_MAX }, (_unused, index) => `l${String(index)}`);
  const state = (container: HTMLElement, id: string): string | null => container.querySelector(`[data-id="${id}"]`)?.getAttribute("data-moving") ?? null;
  const movingIds = (container: HTMLElement): string[] =>
    [...container.querySelectorAll<HTMLElement>("[data-id]")].filter((host) => host.getAttribute("data-moving") === "on").map((host) => host.getAttribute("data-id") ?? "");
  /** MOTION_LOOP_MAX one-cost hosts, `l0` the oldest, which the pointer is on. */
  const board = (): ReactElement => (
    <div>
      {HOSTS.map((id, index) => (
        <Loop key={id} id={id} cost={1} look="glow" rank={index === 0 ? HOVERED : REST_LOOP_RANK} />
      ))}
    </div>
  );

  it("R5390000 the loops stage keeps MOTION_LOOP_SHED_MAX moving, the hovered host first, the still stage none, and full brings every one back", () => {
    const { container } = render(board());
    expect(movingIds(container)).toEqual(HOSTS);
    act(() => {
      setShedLevel(SHED_LOOPS);
    });
    // The hovered host, then the newest of the rest: the seven newest.
    expect(movingIds(container)).toEqual(["l0", ...HOSTS.slice(HOSTS.length - (MOTION_LOOP_SHED_MAX - 1))]);
    expect(movingIds(container)).toHaveLength(MOTION_LOOP_SHED_MAX);
    act(() => {
      setShedLevel(SHED_STILL);
    });
    expect(movingIds(container)).toEqual([]);
    expect(state(container, "l0"), "the hovered host's loops hold too").toBe("held");
    act(() => {
      setShedLevel(SHED_FULL);
    });
    expect(movingIds(container)).toEqual(HOSTS);
  });

  it("R5390000 every stage past the still stage holds every loop, and recovery restores the stages in order", () => {
    const { container } = render(board());
    for (let stage = SHED_STILL; stage <= SHED_MAX; stage += 1) {
      act(() => {
        setShedLevel(stage);
      });
      expect(movingIds(container), `stage ${stage}`).toEqual([]);
    }
    act(() => {
      setShedLevel(SHED_LOOPS);
    });
    expect(movingIds(container)).toHaveLength(MOTION_LOOP_SHED_MAX);
  });

  it("R5390000 a host that mounts at a shed stage joins its budget", () => {
    act(() => {
      setShedLevel(SHED_STILL);
    });
    const { container } = render(board());
    expect(movingIds(container)).toEqual([]);
    act(() => {
      setShedLevel(SHED_FULL);
    });
    expect(movingIds(container)).toHaveLength(MOTION_LOOP_MAX);
  });

  it("R5390000 at SHED_MAX the glowing hand has no moving card, and at SHED_FULL its newest MOTION_LOOP_MAX do", () => {
    const { container } = render(glowingHand(IDS));
    expect(moving(container)).toHaveLength(MOTION_LOOP_MAX);
    act(() => {
      setShedLevel(SHED_MAX);
    });
    expect(moving(container)).toHaveLength(0);
    expect(held(container)).toHaveLength(IDS.length);
    act(() => {
      setShedLevel(SHED_FULL);
    });
    expect(moving(container)).toHaveLength(MOTION_LOOP_MAX);
  });
});

describe("R5389000 each host claims what it runs", () => {
  const NONE: CardLoopsInput = {
    glow: false,
    shield: false,
    aura: false,
    marks: 0,
    spent: false,
    sick: false,
    mythicInHand: false,
    faceDown: null,
    countered: false,
    dormant: false,
  };

  it("R5389000 cardLoops costs what each decoration runs", () => {
    expect(cardLoops(NONE)).toEqual({ cost: 0, look: "" });
    expect(cardLoops({ ...NONE, glow: true })).toEqual({ cost: 1, look: "glow" });
    expect(cardLoops({ ...NONE, aura: true, marks: 1 })).toEqual({ cost: 2 + MARK_MOTE_PHASES + 1, look: "marks:1" });
    // Brittle's last count draws the aura with no badge.
    expect(cardLoops({ ...NONE, aura: true }).cost).toBe(MOTION_LOOP_COSTS.aura + MARK_MOTE_PHASES);
    expect(cardLoops({ ...NONE, faceDown: "back" }).cost).toBe(2);
    expect(cardLoops({ ...NONE, faceDown: "back", glow: true })).toEqual({ cost: 1, look: "glow" });
    expect(cardLoops({ ...NONE, faceDown: "unrevealed" })).toEqual({ cost: 3, look: "breath,veil" });
    expect(cardLoops({ ...NONE, shield: true, spent: true, sick: true }).cost).toBe(3);
    expect(cardLoops({ ...NONE, mythicInHand: true, countered: true }).cost).toBe(1 + 2);
    expect(cardLoops({ ...NONE, dormant: true }).cost).toBe(2);
    expect(cardLoops({ ...NONE, glow: true, sick: true }).look).toBe("glow,sick");
  });

  it("R5389000 a Dormant backrow card claims its seal's loops and holds them under reduced motion", () => {
    // The backrow hands Card its own view as the card, which says `slumber` (Backrow.tsx).
    const sleeping = { ...card({ instanceId: "b1", defId: "stinkyscape-023" }), slumber: { turns: 2 } };
    const awake = card({ instanceId: "b2", defId: "stinkyscape-023" });
    const { getByTestId } = render(
      <div>
        <Card card={sleeping} testId="sleeping" type="Field Spell" onField className="card-backrow" />
        <Card card={awake} testId="awake" type="Field Spell" onField className="card-backrow" />
      </div>,
    );
    expect(getByTestId("sleeping").getAttribute("data-loop-motion")).toBe("on");
    expect(getByTestId("awake").hasAttribute("data-loop-motion")).toBe(false);
    act(() => {
      writeSettings({ reduceMotion: true });
    });
    expect(getByTestId("sleeping").getAttribute("data-loop-motion")).toBe("held");
  });

  it("R5389000 a board hero portrait claims its breath and motes; other portraits claim none", () => {
    // R5391000: the motes drift in PORTRAIT_MOTE_PHASES groups, so that is what the idle runs (not one a mote).
    expect(PORTRAIT_LOOPS).toBe(MOTION_LOOP_COSTS.portraitBreath + PORTRAIT_MOTE_PHASES);
    const { container } = render(
      <div>
        <PortraitArt portrait="timmy" budgeted />
        <PortraitArt portrait="timmy" budgeted />
        <PortraitArt portrait="timmy" />
      </div>,
    );
    const arts = [...container.querySelectorAll<HTMLElement>(".portrait-art")];
    expect(arts[0]?.querySelectorAll(".portrait-art-mote")).toHaveLength(PORTRAIT_MOTE_COUNT);
    // Both heroes' idle fits the budget, so an opening board moves as it did before the budget.
    expect(arts.map((art) => art.getAttribute("data-loop-motion"))).toEqual(["on", "on", null]);
    expect(2 * PORTRAIT_LOOPS).toBeLessThanOrEqual(MOTION_LOOP_MAX);
    // A host of the rest tier newer than both takes what the older of them needs.
    render(<Loop id="filler" cost={MOTION_LOOP_MAX - PORTRAIT_LOOPS} look="glow" />);
    expect(arts.map((art) => art.getAttribute("data-loop-motion"))).toEqual(["held", "on", null]);
  });

  it("R5389000 hinderedCrystals reads the rider, capped at the crystals shown", () => {
    const side = (label: string | null, mana = { current: 1, max: 3 }) => ({
      mana,
      modifiers: label === null ? [] : [{ id: "nextTurnMana", label }],
    });
    expect(hinderedCrystals(side(null))).toBe(0);
    expect(hinderedCrystals(side("Next refresh +2 mana"))).toBe(0);
    expect(hinderedCrystals(side("Next refresh −2 mana"))).toBe(2);
    expect(hinderedCrystals(side("Next refresh −5 mana"))).toBe(3);
    expect(hinderedCrystals(side("Next refresh −5 mana", { current: 4, max: 2 }))).toBe(4);
  });
});

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Every stylesheet of the client, by its path from src. */
function sheets(): string[] {
  return readdirSync(SRC, { recursive: true, encoding: "utf8" }).filter((path) => path.endsWith(".css"));
}

/** Each innermost rule of `css` (a declaration block holds no brace): its selector text and its body. */
function rules(css: string): { selector: string; body: string }[] {
  const found: { selector: string; body: string }[] = [];
  for (const chunk of css.replace(/\/\*[\s\S]*?\*\//g, "").split("}")) {
    const open = chunk.lastIndexOf("{");
    if (open < 0) continue;
    const head = chunk.slice(0, open);
    found.push({ selector: head.slice(head.lastIndexOf("{") + 1).trim(), body: chunk.slice(open + 1) });
  }
  return found;
}

/** The keyframes an `infinite` `animation:` shorthand in `body` names, or null. */
function loopIn(body: string): string | null {
  for (const declaration of body.split(";")) {
    const [property, value] = declaration.split(":", 2).map((part) => part.trim());
    if (property !== "animation" || value === undefined) continue;
    const words = value.split(" ").filter((word) => word !== "");
    if (words.includes("infinite")) return words[0] ?? null;
  }
  return null;
}

describe("R5389000 the stylesheets hold every budgeted loop to its host", () => {
  it("R5389000 every budgeted loop rule takes its play state from --loop-play", () => {
    const named = new Set<string>();
    for (const path of sheets()) {
      for (const { selector, body } of rules(readFileSync(join(SRC, path), "utf8"))) {
        const loop = loopIn(body);
        if (loop === null || !MOTION_LOOP_KEYFRAMES.includes(loop)) continue;
        named.add(loop);
        expect(body, `${path}: ${selector}`).toMatch(/animation-play-state:\s*var\(--loop-play,\s*(running|paused)\)/);
      }
    }
    // Every keyframes name on the list loops somewhere, so the list names nothing stale.
    expect([...named].sort()).toEqual([...MOTION_LOOP_KEYFRAMES].sort());
    const index = readFileSync(join(SRC, "index.css"), "utf8");
    expect(index).toMatch(/\[data-loop-motion="held"\]\s*\{\s*--loop-play:\s*paused;\s*\}/);
    expect(index).toMatch(/\[data-loop-motion="on"\]\s*\{\s*--loop-play:\s*running;\s*\}/);
  });
});
