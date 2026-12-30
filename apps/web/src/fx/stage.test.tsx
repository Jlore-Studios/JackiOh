// Polish 1 (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, B46–B48): the stage cues. The board shows the view from before
// a burst until the whole burst has played (BUILD M5-T4), so the layer carries a moved card with a
// stand-in (B46), hides a card the burst has taken away (B47) and aims an attacker's lunge (B48).

import type { CardView, GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { MIN_ENTRY_MS, createAnimationQueue, planEntries, slamEntries, waveEntries, type AnimationEntry } from "../game/animations.ts";
import { testid } from "../game/contract.ts";
import { UNIT_CHARGE_MS, UNIT_SLAM } from "../game/damageFeel.ts";
import { LANDING_CARD_TESTID, LANDING_TESTID, setLanding } from "../game/drag/landing.ts";
import { CardFace } from "../cards/CardFace.tsx";
import { faceModel } from "../cards/model.ts";
import { def } from "../test/catalog.ts";
import { readRootVar } from "../game/rootVars.ts";
import { cssNumber } from "../test/cssNumber.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { fullBoardView, withEvents } from "../test/fixtures.ts";
import { readSheet } from "../test/setup.ts";
import {
  FX_CONCEAL_AT,
  FX_FLYING_LUNGE_LIFT,
  FX_HOLD_MAX_MS,
  FX_INTENSITY_SCALE,
  FX_LUNGE_CONTACT_AT,
  FX_LUNGE_MAX_PX,
  FX_LUNGE_MIN_PX,
  FX_MIND_CONTROL_FLIGHT_FRACTION,
  FX_PARTICLE_CAP,
  FX_SHOT_LAUNCH_AT,
  FX_SLAM_AT,
  FX_SPELL_BURST_AT,
  FX_STARSHIP_RAM_TURN_DEG,
} from "./constants.ts";
import { createFxDirector, type FxDirectorOptions } from "./director.ts";
import { landingBox, standInCopy } from "./dom.ts";
import FxLayer from "./FxLayer.tsx";
import { createFxMemory } from "./memory.ts";
import { resetFxSettingsForTests } from "./settings.ts";
import { planFx } from "./cues.ts";
import { planStage } from "./stage.ts";
import { slamLandMs } from "./cues.ts";
import type { FxAnchor, FxBox, FxCue, FxFrameSource, FxPlanEnv } from "./types.ts";

beforeEach(() => {
  localStorage.clear();
  resetFxSettingsForTests();
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
  resetFxSettingsForTests();
});

/* fullBoardView's ids: your units u1..u5, the enemy's u6..u10, your hand c11..c14. */
const MINE = "u1";
const ENEMY = "u6";
const HAND = "c11";

function env(intensity: number = FX_INTENSITY_SCALE.normal): FxPlanEnv {
  return { intensity, card: () => undefined, memory: createFxMemory() };
}

function entryOf(events: GameEvent[], D: number, view: PlayerView = fullBoardView()): { entry: AnimationEntry; view: PlayerView } {
  const shown = withEvents(view, events);
  const entries = planEntries(events, shown, false);
  expect(entries).toHaveLength(1);
  return { entry: { ...entries[0]!, durationMs: D }, view: shown };
}

function stage(events: GameEvent[], D = 400, intensity?: number): FxCue[] {
  const { entry, view } = entryOf(events, D);
  return planStage(entry, view, env(intensity));
}

const tid = (testid: string): FxAnchor => ({ kind: "testid", testid });

const play = (player: "p1" | "p2", instanceId: string): GameEvent => ({
  type: "cardPlayed",
  player,
  instanceId,
  defId: "core-019",
  costPaid: 3,
});
const summon = (player: "p1" | "p2", instanceId: string, lane = 3): GameEvent => ({
  type: "summoned",
  player,
  instanceId,
  defId: "core-019",
  row: "units",
  lane,
});

/* The planner */

describe("B46 stand-ins are planned for every card the burst moves onto the board", () => {
  it("B46 a unit played from the viewer's hand flies from its hand card to its zone and lands on the slam; the hand card hides at once", () => {
    const D = 400;
    expect(stage([play("p1", HAND), summon("p1", HAND)], D)).toEqual([
      { kind: "hold", from: tid(`hand-card-${HAND}`), to: tid("zone-you-units-3"), delayMs: 0, landMs: Math.round(FX_SLAM_AT * D), durationMs: FX_HOLD_MAX_MS },
      { kind: "conceal", testid: `hand-card-${HAND}`, mode: "now", delayMs: 0, durationMs: FX_HOLD_MAX_MS },
    ]);
  });

  it("R227 a trap set face-down flies from its hand card, which still carries the id the trap had (formerId)", () => {
    const D = 400;
    const set: GameEvent[] = [
      { type: "cardPlayed", player: "p1", instanceId: "c99", defId: "core-041", costPaid: 1, formerId: HAND },
      { type: "summoned", player: "p1", instanceId: "c99", defId: "core-041", row: "backrow", lane: 2, formerId: HAND },
    ];
    expect(stage(set, D)).toEqual([
      { kind: "hold", from: tid(`hand-card-${HAND}`), to: tid("zone-you-backrow-2"), delayMs: 0, landMs: Math.round(FX_SLAM_AT * D), durationMs: FX_HOLD_MAX_MS, set: true },
      { kind: "conceal", testid: `hand-card-${HAND}`, mode: "now", delayMs: 0, durationMs: FX_HOLD_MAX_MS },
    ]);
  });

  it("R2111000 a card landing in a backrow zone is laid down: its hold says set, and a unit's does not", () => {
    expect(
      stage(
        [
          { type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 1 },
          { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 },
        ],
        400,
      ),
    ).toEqual([
      { kind: "hold", from: tid("hand-opponent"), to: tid("zone-opponent-backrow-3"), delayMs: 0, landMs: Math.round(FX_SLAM_AT * 400), durationMs: FX_HOLD_MAX_MS, set: true },
    ]);
    for (const cue of stage([play("p2", "c99"), summon("p2", "c99", 2)])) expect(cue).not.toHaveProperty("set");
  });

  it("B46 the opponent's unit flies from the opponent's hand of backs (R202: a back, never a face)", () => {
    const cues = stage([play("p2", "c99"), summon("p2", "c99", 2)]);
    expect(cues).toEqual([
      { kind: "hold", from: tid("hand-opponent"), to: tid("zone-opponent-units-2"), delayMs: 0, landMs: 240, durationMs: FX_HOLD_MAX_MS },
    ]);
  });

  it("B46 a unit summoned out of nowhere the viewer can see (a token, a Cry's summon) drops in as a light", () => {
    expect(stage([summon("p1", "t50", 4)], 250)).toEqual([
      { kind: "hold", from: null, to: tid("zone-you-units-4"), delayMs: 0, landMs: Math.round(FX_SLAM_AT * 250), durationMs: FX_HOLD_MAX_MS },
    ]);
  });

  it("B46 a stolen unit flies from its old place to its new zone over the mind-control flight and hides where it was", () => {
    const D = 450;
    expect(stage([{ type: "controlChanged", instanceId: ENEMY, controller: "p1", row: "units", lane: 4 }], D)).toEqual([
      { kind: "hold", from: tid(`card-${ENEMY}`), to: tid("zone-you-units-4"), delayMs: 0, landMs: Math.round(FX_MIND_CONTROL_FLIGHT_FRACTION * D), durationMs: FX_HOLD_MAX_MS },
      { kind: "conceal", testid: `card-${ENEMY}`, mode: "now", delayMs: 0, durationMs: FX_HOLD_MAX_MS },
    ]);
  });
});

describe("B47 a card the burst has taken away stays hidden once its own motion ends", () => {
  it("R10184000 a Spell's card is hidden from its burst on, while it is still animating", () => {
    const D = 400;
    const burst = Math.round(FX_SPELL_BURST_AT * D);
    const { entry, view } = entryOf([play("p1", HAND)], D);
    const shown = { ...view, you: { ...view.you, hand: (view.you.hand as CardView[]).map((c) => (c.instanceId === HAND ? { ...c, defId: "core-035" } : c)) } };
    const spellEnv: FxPlanEnv = { ...env(), card: () => ({ type: "Spell" }) };
    const spellEntry = { ...entry, events: [{ ...play("p1", HAND), defId: "core-035" } as GameEvent], view: shown };
    expect(planStage(spellEntry, shown, spellEnv)).toEqual([
      { kind: "conceal", testid: `hand-card-${HAND}`, mode: "under", delayMs: 0, durationMs: FX_HOLD_MAX_MS },
      { kind: "conceal", testid: `hand-card-${HAND}`, mode: "now", delayMs: burst, durationMs: FX_HOLD_MAX_MS },
    ]);
    // "now" bites while the card still plays its lift (fx.css), where "after" waits for the lift to end.
    const rules = parseSheet(readSheet("src/fx/fx.css")).rules;
    const hides = rules.filter((rule) => rule.decls.get("opacity") === "0 !important").flatMap((rule) => rule.selectors);
    expect(hides).toContain('[data-fx-concealed="now"]');
    // And "under" only lowers it: the card stays drawn until the burst.
    // Two attributes, so it outranks `[data-animating="cardPlayed"]`'s --z-modal (animations.css).
    const under = rules.find((rule) => rule.selectors.includes('[data-animating][data-fx-concealed="under"]'));
    expect(under?.decls.get("z-index")).toBe("var(--z-raised)");
    expect(under?.decls.has("opacity")).toBe(false);
  });

  it("B47 the viewer's spell leaves the hand after its lift, not before", () => {
    const D = 400;
    expect(stage([play("p1", HAND)], D)).toEqual([
      { kind: "conceal", testid: `hand-card-${HAND}`, mode: "after", delayMs: Math.round(FX_CONCEAL_AT * D), durationMs: FX_HOLD_MAX_MS },
    ]);
  });

  it("B47 a destroyed, exiled or bounced board card hides after its dissolve; one off the board hides nothing", () => {
    const D = 350;
    const after = (id: string): FxCue => ({ kind: "conceal", testid: `card-${id}`, mode: "after", delayMs: Math.round(FX_CONCEAL_AT * D), durationMs: FX_HOLD_MAX_MS });
    expect(stage([{ type: "destroyed", instanceId: ENEMY, owner: "p2" } as GameEvent], D)).toEqual([after(ENEMY)]);
    expect(stage([{ type: "exiled", instanceId: MINE, owner: "p1" } as GameEvent], D)).toEqual([after(MINE)]);
    expect(stage([{ type: "bounced", instanceId: MINE, owner: "p1" } as GameEvent], D)).toEqual([after(MINE)]);
    expect(stage([{ type: "destroyed", instanceId: "gone", owner: "p2" } as GameEvent], D)).toEqual([]);
  });

  it("B47 the opponent's play hides nothing: the viewer sees only backs in that hand", () => {
    expect(stage([play("p2", "c99")])).toEqual([]);
  });
});

describe("B48 the lunge is aimed at what it attacks", () => {
  it("B48 an attack on a unit aims the attacker at that card and throws a spark there on contact", () => {
    const D = 350;
    const cues = stage([{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }], D);
    expect(cues).toHaveLength(2);
    expect(cues[0]).toEqual({ kind: "lunge", attacker: `card-${MINE}`, target: `card-${ENEMY}`, delayMs: 0, durationMs: D });
    expect(cues[1]).toMatchObject({ kind: "burst", preset: "spark", at: tid(`card-${ENEMY}`), delayMs: Math.round(FX_LUNGE_CONTACT_AT * D) });
  });

  it("B48 an attack on a hero aims at that hero's portrait, from either seat", () => {
    expect(stage([{ type: "attackDeclared", attackerId: MINE, targetId: "hero-p2", forced: false }])[0]).toMatchObject({
      kind: "lunge",
      target: "hero-opponent",
    });
    expect(stage([{ type: "attackDeclared", attackerId: ENEMY, targetId: "hero-p1", forced: false }])[0]).toMatchObject({
      kind: "lunge",
      attacker: `card-${ENEMY}`,
      target: "hero-you",
    });
  });

  it("B48 an attacker or a target the view does not render aims nothing", () => {
    expect(stage([{ type: "attackDeclared", attackerId: "nobody", targetId: ENEMY, forced: false }])).toEqual([]);
    expect(stage([{ type: "attackDeclared", attackerId: MINE, targetId: "nobody", forced: false }])).toEqual([]);
  });
});

describe("R200 stage cues pace nothing", () => {
  it("R200 every stage cue starts inside its entry, a stand-in lands inside it, a lunge ends with it, and nothing is held past FX_HOLD_MAX_MS", () => {
    const samples: GameEvent[][] = [
      [play("p1", HAND), summon("p1", HAND)],
      [play("p2", "c99"), summon("p2", "c99")],
      [summon("p1", "t50")],
      [play("p1", HAND)],
      [{ type: "destroyed", instanceId: ENEMY, owner: "p2" } as GameEvent],
      [{ type: "controlChanged", instanceId: ENEMY, controller: "p1", row: "units", lane: 4 }],
      [{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }],
    ];
    for (const events of samples) {
      for (let D = MIN_ENTRY_MS; D <= 1400; D += 7) {
        for (const cue of stage(events, D)) {
          expect(cue.delayMs, JSON.stringify(cue)).toBeGreaterThanOrEqual(0);
          expect(cue.delayMs, JSON.stringify(cue)).toBeLessThanOrEqual(D);
          if (cue.kind === "hold") expect(cue.landMs).toBeLessThanOrEqual(D);
          // A lunge is the entry's own motion; holds and conceals last until the board shows the next
          // view, which R200 caps at FX_HOLD_MAX_MS.
          if (cue.kind === "lunge") expect(cue.durationMs).toBeLessThanOrEqual(D);
          if (cue.kind === "hold" || cue.kind === "conceal") expect(cue.durationMs).toBe(FX_HOLD_MAX_MS);
        }
      }
    }
  });

  it("R200 at intensity 0 the layer is off and plans no stage cue", () => {
    expect(stage([play("p1", HAND), summon("p1", HAND)], 400, 0)).toEqual([]);
  });
});

/* The DOM side */

/** jsdom lays nothing out, so every element the director measures gets a fixed rectangle. */
function place(element: Element, box: FxBox): void {
  element.getBoundingClientRect = () =>
    ({ x: box.x, y: box.y, left: box.x, top: box.y, width: box.width, height: box.height, right: box.x + box.width, bottom: box.y + box.height, toJSON: () => ({}) }) as DOMRect;
}

function boardElement(testid: string, box: FxBox, html = ""): HTMLElement {
  const el = document.createElement("div");
  el.setAttribute("data-testid", testid);
  el.innerHTML = html;
  place(el, box);
  document.body.appendChild(el);
  return el;
}

const HAND_BOX: FxBox = { x: 100, y: 600, width: 60, height: 82 };
const ZONE_BOX: FxBox = { x: 300, y: 300, width: 240, height: 84 };
const ENEMY_BOX: FxBox = { x: 300, y: 100, width: 60, height: 82 };

function directorHarness(over: Partial<FxDirectorOptions> = {}) {
  let t = 1000;
  const pending = new Map<number, (ms: number) => void>();
  const scrolled = new Set<() => void>();
  let next = 1;
  const frames: FxFrameSource = {
    request(callback) {
      pending.set(next, callback);
      next += 1;
      return next - 1;
    },
    cancel(handle) {
      pending.delete(handle);
    },
  };
  const root = document.createElement("div");
  document.body.appendChild(root);
  const measure = (anchor: FxAnchor): FxBox | null => {
    if (anchor.kind !== "testid") return null;
    const el = document.querySelector(`[data-testid="${anchor.testid}"]`);
    if (el === null) return null;
    const r = el.getBoundingClientRect();
    return r.width === 0 && r.height === 0 ? null : { x: r.left, y: r.top, width: r.width, height: r.height };
  };
  const director = createFxDirector({
    surface: null,
    domRoot: root,
    now: () => t,
    frames,
    visibility: { hidden: () => false, subscribe: () => () => undefined },
    measure,
    shakeSink: { apply: () => undefined, clear: () => undefined },
    seed: 7,
    capacity: FX_PARTICLE_CAP,
    viewport: {
      subscribe(listener) {
        scrolled.add(listener);
        return () => scrolled.delete(listener);
      },
    },
    ...over,
  });
  return {
    root,
    director,
    /** Frames the director has asked for and not had yet. */
    pendingFrames: (): number => pending.size,
    /** The page scrolled or resized. */
    scroll(): void {
      for (const listener of [...scrolled]) listener();
    },
    frameAt(ms: number): void {
      t = ms;
      const due = [...pending.values()];
      pending.clear();
      for (const callback of due) callback(t);
    },
    now: () => t,
  };
}

function textNodes(root: Node): Text[] {
  const out: Text[] = [];
  const walker = document.createTreeWalker(root, 4);
  while (walker.nextNode() !== null) out.push(walker.currentNode as Text);
  return out;
}

describe("B46 the stand-in in the page", () => {
  it("B46 a stand-in is a copy of the card with no testid, no interaction and no text node, landing card-shaped in the zone", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX, '<span class="card-name" title="x">Tempo Timmy</span><button data-testid="inner" tabindex="0">go</button>');
    hand.className = "card card-hand";
    hand.setAttribute("data-legal", "true");
    hand.setAttribute("role", "button");
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();

    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));

    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(hold).not.toBeNull();
    if (hold === null) return;
    expect(hold.getAttribute("data-look")).toBe("card");
    expect(hold.getAttribute("aria-hidden")).toBe("true");
    expect(hold.querySelectorAll("[data-testid], [role], [tabindex], [data-legal], [title]")).toHaveLength(0);
    expect(textNodes(hold)).toEqual([]);
    expect([...hold.querySelectorAll(".fx-hold-text")].map((s) => s.getAttribute("data-text"))).toEqual(["Tempo Timmy", "go"]);
    const land = landingBox(ZONE_BOX, HAND_BOX);
    expect(hold.style.getPropertyValue("--fx-x")).toBe(`${land.x}px`);
    expect(hold.style.getPropertyValue("--fx-h")).toBe(`${land.height}px`);
    expect(hold.style.getPropertyValue("--fx-land-ms")).toBe(`${Math.round(FX_SLAM_AT * 400)}ms`);
    const dx = HAND_BOX.x + HAND_BOX.width / 2 - (land.x + land.width / 2);
    expect(hold.style.getPropertyValue("--fx-dx")).toBe(`${dx}px`);
    // The card it stands in for is hidden in the same task, so no paint shows both or neither.
    expect(hand.getAttribute("data-fx-concealed")).toBe("now");
    expect(document.querySelectorAll(`[data-testid="hand-card-${HAND}"]`)).toHaveLength(1);
  });

  it('R2111000 a stand-in landing in a backrow zone carries data-land="set", one in a unit zone none', () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card card-hand";
    boardElement("zone-you-backrow-2", ZONE_BOX);
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();

    h.director.play(
      stage([
        { type: "cardPlayed", player: "p1", instanceId: "c99", defId: "core-041", costPaid: 1, formerId: HAND },
        { type: "summoned", player: "p1", instanceId: "c99", defId: "core-041", row: "backrow", lane: 2, formerId: HAND },
      ]),
    );
    expect(h.root.querySelector('[data-fx="hold"]')?.getAttribute("data-land")).toBe("set");

    h.director.release();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    const hold = h.root.querySelector('[data-fx="hold"]');
    expect(hold).not.toBeNull();
    expect(hold?.hasAttribute("data-land")).toBe(false);
  });

  it("B46 release() removes every stand-in and un-hides every card at once; the rest keeps running", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    h.director.play([
      ...stage([play("p1", HAND), summon("p1", HAND)]),
      { kind: "banner", text: "Your turn", tone: "you", delayMs: 0, durationMs: 900 },
    ]);
    h.frameAt(1016);
    expect(h.root.querySelectorAll('[data-fx="hold"]')).toHaveLength(1);
    expect(h.root.querySelectorAll('[data-fx="banner"]')).toHaveLength(1);

    h.director.release();
    expect(h.root.querySelectorAll('[data-fx="hold"]')).toHaveLength(0);
    expect(hand.hasAttribute("data-fx-concealed")).toBe(false);
    expect(h.root.querySelectorAll('[data-fx="banner"]')).toHaveLength(1);
  });

  it("R200 a stand-in the board never catches up with is undone once FX_HOLD_MAX_MS has passed, on the layer's next frame or play", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    h.frameAt(1000 + FX_HOLD_MAX_MS - 1);
    expect(h.root.querySelectorAll('[data-fx="hold"]')).toHaveLength(1);
    // Anything that wakes the layer past the cap finds the stand-in expired.
    h.director.play([{ kind: "banner", text: "Your turn", tone: "you", delayMs: 0, durationMs: 900 }]);
    h.frameAt(1000 + FX_HOLD_MAX_MS);
    expect(h.root.querySelectorAll('[data-fx="hold"]')).toHaveLength(0);
    expect(hand.hasAttribute("data-fx-concealed")).toBe(false);
  });

  it("B46 a parked stand-in keeps no frame loop running and measures nothing until the board moves under it", () => {
    // Re-measuring the zone every frame forced a layout per frame for the rest of the burst.
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    const zone = boardElement("zone-you-units-3", ZONE_BOX);
    let measured = 0;
    const rect = zone.getBoundingClientRect.bind(zone);
    zone.getBoundingClientRect = () => {
      measured += 1;
      return rect();
    };
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]')!;
    const placedAt = measured;
    h.frameAt(1016);
    expect(h.pendingFrames()).toBe(0);
    expect(measured).toBe(placedAt);
    expect(h.root.querySelectorAll('[data-fx="hold"]')).toHaveLength(1);

    // A scroll moves the zone: the stand-in follows by translate alone, its box untouched.
    const left = hold.style.getPropertyValue("--fx-x");
    place(zone, { ...ZONE_BOX, y: ZONE_BOX.y - 40 });
    h.scroll();
    expect(h.pendingFrames()).toBe(1);
    h.frameAt(1032);
    expect(hold.style.getPropertyValue("translate")).toBe("0px -40px");
    expect(hold.style.getPropertyValue("--fx-x")).toBe(left);
    expect(h.pendingFrames()).toBe(0);

    place(zone, ZONE_BOX);
    h.scroll();
    h.frameAt(1048);
    expect(hold.style.getPropertyValue("translate")).toBe("");
  });

  it("B46 a stand-in follows the board shake while it lasts, then stops measuring", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    const zone = boardElement("zone-you-units-3", ZONE_BOX);
    const offsets: number[] = [];
    const h = directorHarness({
      shakeSink: {
        apply: (offset) => {
          offsets.push(offset.x);
          place(zone, { ...ZONE_BOX, x: ZONE_BOX.x + offset.x });
        },
        clear: () => place(zone, ZONE_BOX),
      },
    });
    h.director.play([...stage([play("p1", HAND), summon("p1", HAND)]), { kind: "shake", trauma: 1, delayMs: 0 }]);
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]')!;
    let t = 1000;
    while (h.pendingFrames() > 0 && t < 4000) {
      t += 16;
      h.frameAt(t);
      const shift = Number.parseFloat(hold.style.getPropertyValue("translate") || "0");
      if (h.pendingFrames() > 0) expect(shift).toBeCloseTo(cssNumber(offsets.at(-1) ?? 0), 6);
    }
    expect(offsets.length).toBeGreaterThan(3);
    expect(h.pendingFrames()).toBe(0);
    expect(hold.style.getPropertyValue("translate")).toBe("");
  });

  it("B46 the stand-in plays what the board plays on the card it carries (a Cry's buff, a transform), but not the card's own lift", async () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    hand.setAttribute("data-animating", "cardPlayed");
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    const copy = h.root.querySelector<HTMLElement>('[data-fx="hold"] .fx-hold-card')!;
    expect(copy.hasAttribute("data-animating")).toBe(false);

    hand.setAttribute("data-animating", "buffed");
    await Promise.resolve();
    expect(copy.getAttribute("data-animating")).toBe("buffed");
    hand.setAttribute("data-animating", "transformed");
    await Promise.resolve();
    expect(copy.getAttribute("data-animating")).toBe("transformed");
    hand.removeAttribute("data-animating");
    await Promise.resolve();
    expect(copy.hasAttribute("data-animating")).toBe(false);

    h.director.release();
    hand.setAttribute("data-animating", "damage");
    await Promise.resolve();
    expect(copy.hasAttribute("data-animating")).toBe(false);
  });

  it("R200 a stand-in's copy has no data-animating of its own: it echoes the carried card's and drops it before any other task runs", async () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    const animatingInLayer = (): Element[] => [...h.root.querySelectorAll("[data-animating]")];
    expect(animatingInLayer()).toEqual([]);

    hand.setAttribute("data-animating", "damage");
    await Promise.resolve();
    expect(animatingInLayer().map((el) => el.getAttribute("data-animating"))).toEqual(["damage"]);

    // The runner takes the card's attribute away; the copy's goes in the same task, so a wait on
    // `[data-animating]` (cy.settled) ends exactly when it would without the layer.
    let seenByNextTask: number | null = null;
    const nextTask = new Promise<void>((done) => {
      setTimeout(() => {
        seenByNextTask = animatingInLayer().length;
        done();
      }, 0);
    });
    hand.removeAttribute("data-animating");
    await Promise.resolve();
    expect(animatingInLayer()).toEqual([]);
    await nextTask;
    expect(seenByNextTask).toBe(0);
  });

  it("B46 with nothing to copy the stand-in is a card-shaped light that drops in", () => {
    boardElement("zone-you-units-4", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([summon("p1", "t50", 4)]));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(hold?.getAttribute("data-look")).toBe("glow");
    expect(hold?.querySelector(".fx-hold-glow")).not.toBeNull();
    expect(hold?.style.getPropertyValue("--fx-o0")).toBe("0");
  });

  it("B46 the opponent's back is copied from the last card in their hand", () => {
    boardElement("hand-opponent", { x: 0, y: 0, width: 400, height: 90 }, '<div class="card card-back" id="b1"></div><div class="card card-back" id="b2"></div>');
    const backs = document.querySelectorAll(".card-back");
    place(backs[0]!, { x: 10, y: 5, width: 50, height: 70 });
    place(backs[1]!, { x: 70, y: 5, width: 50, height: 70 });
    boardElement("zone-opponent-units-2", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p2", "c99"), summon("p2", "c99", 2)]));
    const copy = h.root.querySelector('[data-fx="hold"] .fx-hold-card');
    expect(copy?.classList.contains("card-back")).toBe(true);
    expect(copy?.hasAttribute("id")).toBe(false);
  });

  it("B46 an effect aimed at a carried card lands on its stand-in, not on the empty place it left", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]')!;
    const land = landingBox(ZONE_BOX, HAND_BOX);
    place(hold, land);
    h.director.play([{ kind: "splat", tone: "heal", amount: 1, at: tid(`hand-card-${HAND}`), delayMs: 0, durationMs: 500 }]);
    h.frameAt(1016);
    const splat = h.root.querySelector<HTMLElement>('[data-fx="splat"]');
    expect(splat?.style.getPropertyValue("--fx-x")).toBe(`${land.x + land.width / 2}px`);
  });
});

describe("B47 concealing in the page", () => {
  it("B47 an after-conceal is set at its delay and undone on release", () => {
    const card = boardElement(`card-${ENEMY}`, ENEMY_BOX);
    const h = directorHarness();
    const D = 350;
    h.director.play(stage([{ type: "destroyed", instanceId: ENEMY, owner: "p2" } as GameEvent], D));
    h.frameAt(1000);
    expect(card.hasAttribute("data-fx-concealed")).toBe(false);
    h.frameAt(1000 + Math.round(FX_CONCEAL_AT * D));
    expect(card.getAttribute("data-fx-concealed")).toBe("after");
    h.director.release();
    expect(card.hasAttribute("data-fx-concealed")).toBe(false);
  });

  it("B47 clear() undoes every stage effect as well", () => {
    const card = boardElement(`card-${ENEMY}`, ENEMY_BOX);
    const h = directorHarness();
    h.director.play([{ kind: "conceal", testid: `card-${ENEMY}`, mode: "now", delayMs: 0, durationMs: FX_HOLD_MAX_MS }]);
    expect(card.getAttribute("data-fx-concealed")).toBe("now");
    h.director.clear();
    expect(card.hasAttribute("data-fx-concealed")).toBe(false);
  });

  it("R2785000 cut() lands a waiting conceal now, keeps the stand-in and the concealment, and drops every other effect", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card card-hand";
    boardElement("zone-you-units-3", ZONE_BOX);
    const card = boardElement(`card-${ENEMY}`, ENEMY_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    h.director.play(stage([{ type: "destroyed", instanceId: ENEMY, owner: "p2" } as GameEvent], 350));
    h.director.play([{ kind: "splat", tone: "heal", amount: 1, at: tid(`card-${ENEMY}`), delayMs: 0, durationMs: 500 }]);
    h.frameAt(1016);
    expect(h.root.querySelector('[data-fx="splat"]')).not.toBeNull();
    expect(card.hasAttribute("data-fx-concealed")).toBe(false);

    // A skipped set piece: the board stands as the entry would leave it, until it shows the next view.
    h.director.cut();
    expect(h.root.querySelector('[data-fx="splat"]')).toBeNull();
    expect(h.root.querySelector('[data-fx="hold"]')).not.toBeNull();
    expect(hand.getAttribute("data-fx-concealed")).toBe("now");
    expect(card.getAttribute("data-fx-concealed")).toBe("after");
    h.frameAt(2000);
    expect(h.root.querySelector('[data-fx="splat"]')).toBeNull();
    h.director.release();
    expect(hand.hasAttribute("data-fx-concealed")).toBe(false);
    expect(card.hasAttribute("data-fx-concealed")).toBe(false);
  });
});

describe("B48 aiming the lunge in the page", () => {
  it("B48 the attacker is aimed along the line to its target, stopping just into it, and release clears the aim", () => {
    const attacker = boardElement(`card-${MINE}`, { x: 300, y: 300, width: 60, height: 82 });
    boardElement(`card-${ENEMY}`, ENEMY_BOX);
    const h = directorHarness();
    h.director.play(stage([{ type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false }], 350));
    const x = Number.parseFloat(attacker.style.getPropertyValue("--fx-lunge-x"));
    const y = Number.parseFloat(attacker.style.getPropertyValue("--fx-lunge-y"));
    expect(x).toBeCloseTo(0, 5);
    // Straight up the board: 200 px between centers, less 0.55 of the two half-heights (82).
    expect(y).toBeLessThan(-FX_LUNGE_MIN_PX);
    expect(y).toBeGreaterThan(-200);
    h.director.release();
    expect(attacker.style.getPropertyValue("--fx-lunge-x")).toBe("");
  });

  it("R2789000 a Flying lunge arcs and release clears --fx-lunge-lift", () => {
    const attacker = boardElement(`card-${MINE}`, { x: 300, y: 300, width: 60, height: 82 });
    boardElement(`card-${ENEMY}`, ENEMY_BOX);
    const h = directorHarness();
    // A walker's lunge carries no lift.
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: `card-${ENEMY}`, delayMs: 0, durationMs: 350 }]);
    expect(attacker.style.getPropertyValue("--fx-lunge-lift")).toBe("");
    h.director.release();
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: `card-${ENEMY}`, delayMs: 0, durationMs: 350, arc: true }]);
    expect(Number.parseFloat(attacker.style.getPropertyValue("--fx-lunge-lift"))).toBe(FX_FLYING_LUNGE_LIFT);
    // It still aims along the line to the target.
    expect(Number.parseFloat(attacker.style.getPropertyValue("--fx-lunge-y"))).toBeLessThan(-FX_LUNGE_MIN_PX);
    h.director.release();
    expect(attacker.style.getPropertyValue("--fx-lunge-lift")).toBe("");
    expect(attacker.style.getPropertyValue("--fx-lunge-x")).toBe("");
  });

  it("R3334002 a ram turns prow first toward its target, and release clears the turn", () => {
    const attacker = boardElement(`card-${MINE}`, { x: 300, y: 300, width: 60, height: 82 });
    boardElement(`card-${ENEMY}`, ENEMY_BOX);
    boardElement("card-below", { x: 300, y: 600, width: 60, height: 82 });
    const h = directorHarness();
    // Any other lunge turns nothing: jk-lunge's turn falls back to 0deg.
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: `card-${ENEMY}`, delayMs: 0, durationMs: 350 }]);
    expect(attacker.style.getPropertyValue("--fx-lunge-turn")).toBe("");
    h.director.release();
    // A target above turns the ship's prow (its right) up, counterclockwise; one below, clockwise.
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: `card-${ENEMY}`, delayMs: 0, durationMs: 350, ram: true }]);
    expect(attacker.style.getPropertyValue("--fx-lunge-turn")).toBe(`${String(-FX_STARSHIP_RAM_TURN_DEG)}deg`);
    h.director.release();
    expect(attacker.style.getPropertyValue("--fx-lunge-turn")).toBe("");
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: "card-below", delayMs: 0, durationMs: 350, ram: true }]);
    expect(attacker.style.getPropertyValue("--fx-lunge-turn")).toBe(`${String(FX_STARSHIP_RAM_TURN_DEG)}deg`);
    h.director.release();
    expect(attacker.style.getPropertyValue("--fx-lunge-turn")).toBe("");
  });

  it("B48 the aim is at least the BUILD lunge distance and at most FX_LUNGE_MAX_PX", () => {
    const attacker = boardElement(`card-${MINE}`, { x: 0, y: 0, width: 60, height: 82 });
    boardElement(`card-${ENEMY}`, { x: 3000, y: 0, width: 60, height: 82 });
    const h = directorHarness();
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: `card-${ENEMY}`, delayMs: 0, durationMs: 350 }]);
    expect(Number.parseFloat(attacker.style.getPropertyValue("--fx-lunge-x"))).toBeCloseTo(FX_LUNGE_MAX_PX, 5);

    const near = boardElement(`card-${ENEMY}-near`, { x: 10, y: 0, width: 60, height: 82 });
    h.director.play([{ kind: "lunge", attacker: `card-${MINE}`, target: near.getAttribute("data-testid")!, delayMs: 0, durationMs: 350 }]);
    expect(Number.parseFloat(attacker.style.getPropertyValue("--fx-lunge-x"))).toBeCloseTo(FX_LUNGE_MIN_PX, 5);
  });
});

describe("R2800000 a set piece's pull in the page", () => {
  it("R2800000 a pull draws a card toward the set piece's centre, or sinks it in place, and release clears it", () => {
    const card = boardElement(`card-${MINE}`, { x: 100, y: 300, width: 60, height: 82 });
    boardElement("board", { x: 0, y: 0, width: 800, height: 600 });
    const h = directorHarness();
    h.director.play([{ kind: "pull", testid: `card-${MINE}`, to: { kind: "testid", testid: "board" }, delayMs: 0, durationMs: FX_HOLD_MAX_MS }]);
    expect(card.getAttribute("data-fx-pulled")).toBe("true");
    // From the card's centre (130, 341) to the board's (400, 300).
    expect(Number.parseFloat(card.style.getPropertyValue("--fx-pull-x"))).toBeCloseTo(270, 5);
    expect(Number.parseFloat(card.style.getPropertyValue("--fx-pull-y"))).toBeCloseTo(-41, 5);
    h.director.release();
    expect(card.hasAttribute("data-fx-pulled")).toBe(false);
    expect(card.style.getPropertyValue("--fx-pull-x")).toBe("");
    // Pulled toward itself, it sinks where it stands.
    h.director.play([{ kind: "pull", testid: `card-${MINE}`, to: { kind: "testid", testid: `card-${MINE}` }, delayMs: 0, durationMs: FX_HOLD_MAX_MS }]);
    expect(card.style.getPropertyValue("--fx-pull-x")).toBe("0.0px");
    expect(card.style.getPropertyValue("--fx-pull-y")).toBe("0.0px");
    h.director.release();
    expect(card.hasAttribute("data-fx-pulled")).toBe(false);
  });
});

describe("B46 standInCopy and landingBox", () => {
  it("B46 the landing box is the zone's height, the source's shape, centered in the zone and never wider than it", () => {
    const land = landingBox(ZONE_BOX, HAND_BOX);
    expect(land.height).toBe(ZONE_BOX.height - 2);
    expect(land.width).toBeCloseTo((ZONE_BOX.height - 2) * (HAND_BOX.width / HAND_BOX.height), 6);
    expect(land.x + land.width / 2).toBeCloseTo(ZONE_BOX.x + ZONE_BOX.width / 2, 6);
    const narrow = landingBox({ x: 0, y: 0, width: 30, height: 84 }, HAND_BOX);
    expect(narrow.width).toBe(28);
  });

  it("B46 a copy keeps the card's classes and words but never its identity", () => {
    const source = document.createElement("div");
    source.className = "card radiant";
    source.setAttribute("data-testid", "card-u1");
    source.setAttribute("data-cost", "3");
    source.innerHTML = '<span data-keyword="Taunt" aria-label="Taunt">TA</span>';
    const copy = standInCopy(source);
    expect(copy.classList.contains("radiant")).toBe(true);
    expect(copy.classList.contains("fx-hold-card")).toBe(true);
    expect(copy.getAttribute("data-cost")).toBe("3");
    expect(copy.hasAttribute("data-testid")).toBe(false);
    expect(copy.querySelector("[aria-label]")).toBeNull();
    expect(textNodes(copy)).toEqual([]);
    expect(source.getAttribute("data-testid")).toBe("card-u1");
  });
});

/* The layer: the release lands in the same commit as the new board */

describe("B46 FxLayer releases the stage when the shown view changes", () => {
  it("B46 a stand-in lives while the runner holds the view back and is gone in the render that shows the next view", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    boardElement("zone-you-units-3", ZONE_BOX);
    const timers: (() => void)[] = [];
    const queue = createAnimationQueue({ schedule: (fn) => timers.push(fn), reducedMotion: false });
    const frames: FxFrameSource = { request: () => 1, cancel: () => undefined };
    const seams = {
      now: () => 0,
      frames,
      visibility: { hidden: () => false, subscribe: () => () => undefined },
      surface: () => null,
      viewportWidth: () => 1280,
    };
    const before = fullBoardView();
    const tree = (view: PlayerView) => (
      <div className="game">
        <FxLayer queue={queue} view={view} seams={seams} />
      </div>
    );
    const utils = render(tree(before));
    act(() => queue.enqueue([play("p1", HAND), summon("p1", HAND)], before));
    expect(document.querySelectorAll('[data-fx="hold"]')).toHaveLength(1);

    // A rerender with the same view (any state change in Game) keeps it.
    utils.rerender(tree(before));
    expect(document.querySelectorAll('[data-fx="hold"]')).toHaveLength(1);

    act(() => timers.shift()?.());
    utils.rerender(tree(fullBoardView()));
    expect(document.querySelectorAll('[data-fx="hold"]')).toHaveLength(0);
    expect(hand.hasAttribute("data-fx-concealed")).toBe(false);
  });
});

/* #3347: cards that move like cards: a hand play flies within its row's time, from where the drag let go. */
describe("#3347 a card played from the hand flies", () => {
  it("#3347 the hold lands inside its row's time", () => {
    const events = [play("p1", HAND), summon("p1", HAND)];
    const shown = withEvents(fullBoardView(), events);
    const [entry] = planEntries(events, shown, false);
    expect(entry).toBeDefined();
    if (entry === undefined) return;
    const holds = planStage(entry, shown, env()).filter((cue) => cue.kind === "hold");
    expect(holds).toHaveLength(1);
    for (const cue of holds) if (cue.kind === "hold") expect(cue.landMs).toBeLessThanOrEqual(entry.durationMs);
  });

  it("#3347 an opponent's play flies from hand-opponent, a back whose cue names no card", () => {
    const cues = stage([play("p2", "c99"), summon("p2", "c99", 2)]);
    const holds = cues.filter((cue) => cue.kind === "hold");
    expect(holds).toHaveLength(1);
    expect(holds[0]).toMatchObject({ kind: "hold", from: tid("hand-opponent") });
    expect(JSON.stringify(cues)).not.toContain("defId");
    expect(JSON.stringify(cues)).not.toContain("core-019");
  });

  it("#3347 a dropped card's stand-in starts where the pointer let go, centred on that point", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card card-hand";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    setLanding(HAND, { x: 640, y: 450 });
    try {
      h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    } finally {
      setLanding(null);
    }
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(hold).not.toBeNull();
    if (hold === null) return;
    const land = landingBox(ZONE_BOX, HAND_BOX);
    expect(hold.style.getPropertyValue("--fx-dx")).toBe(`${640 - (land.x + land.width / 2)}px`);
    expect(hold.style.getPropertyValue("--fx-dy")).toBe(`${450 - (land.y + land.height / 2)}px`);
    // Turned toward its zone: it starts right of the zone's centre (640 > 420), so counterclockwise.
    expect(Number.parseFloat(hold.style.getPropertyValue("--fx-rot"))).toBeLessThan(0);
  });

  it("#3347 without a release point a stand-in starts from the card's place in the hand, as it did", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card card-hand";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    const land = landingBox(ZONE_BOX, HAND_BOX);
    expect(hold?.style.getPropertyValue("--fx-dx")).toBe(`${HAND_BOX.x + HAND_BOX.width / 2 - (land.x + land.width / 2)}px`);
  });

  /** The hand card of a played Spell, its slot, and the ghost of `dropped` where a drag let it go; the Spell's exit planned. */
  function droppedSpell(dropped: string) {
    const GHOST_BOX: FxBox = { x: 600, y: 400, width: 88, height: 120 };
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    const layer = boardElement(LANDING_TESTID, { x: 0, y: 0, width: 1280, height: 720 });
    layer.className = "drag-layer drag-landing";
    const ghost = boardElement(LANDING_CARD_TESTID, GHOST_BOX);
    ghost.setAttribute("data-instance-id", dropped);
    layer.appendChild(ghost);
    const D = 400;
    const { entry, view } = entryOf([{ ...play("p1", HAND), defId: "core-035" } as GameEvent], D);
    const shown = { ...view, you: { ...view.you, hand: (view.you.hand as CardView[]).map((c) => (c.instanceId === HAND ? { ...c, defId: "core-035" } : c)) } };
    const spellEnv: FxPlanEnv = { ...env(), card: () => ({ type: "Spell" }) };
    const h = directorHarness();
    setLanding(dropped, { x: 644, y: 460 });
    h.director.play([...planFx({ ...entry, view: shown }, shown, spellEnv), ...planStage({ ...entry, view: shown }, shown, spellEnv)]);
    h.frameAt(1000);
    const boxOf = (el: HTMLElement | null) => ["--fx-x", "--fx-y", "--fx-w", "--fx-h"].map((name) => el?.style.getPropertyValue(name));
    return { h, hand, layer, D, GHOST_BOX, exit: () => h.root.querySelector<HTMLElement>('[data-fx="spellExit"]'), boxOf };
  }
  const px = (box: FxBox): string[] => [box.x, box.y, box.width, box.height].map((n) => `${n}px`);

  it("R10184000 a dropped Spell burns away where it was let go: its ghost steps under the exit, goes at the burst and is freed with the view", () => {
    try {
      const { h, hand, layer, D, GHOST_BOX, exit, boxOf } = droppedSpell(HAND);
      expect(boxOf(exit())).toEqual(px(GHOST_BOX));
      expect(exit()?.getAttribute("data-form")).toBe("drop");
      expect(layer.getAttribute("data-fx-concealed")).toBe("under");
      h.frameAt(1000 + Math.round(FX_SPELL_BURST_AT * D) - 1);
      expect(layer.getAttribute("data-fx-concealed")).toBe("under");
      h.frameAt(1000 + Math.round(FX_SPELL_BURST_AT * D));
      expect(layer.getAttribute("data-fx-concealed")).toBe("now");
      expect(hand.getAttribute("data-fx-concealed")).toBe("now");
      h.director.release();
      expect(layer.hasAttribute("data-fx-concealed")).toBe(false);
      expect(hand.hasAttribute("data-fx-concealed")).toBe(false);
    } finally {
      setLanding(null);
    }
    // Under the effects layer (z-index 38) while the exit covers it, above it (--z-drag) otherwise.
    const under = parseSheet(readSheet("src/game/drag/drag.css")).rules.find((rule) => rule.selectors.includes('.drag-landing[data-fx-concealed="under"]'));
    expect(under?.decls.get("z-index")).toBe("var(--z-clock)");
    expect(readSheet("src/surfaces.css")).toMatch(/--z-clock: 37;/);
    // It rests where it was let go, so its exit does not rise off it.
    const still = parseSheet(readSheet("src/fx/fx.css")).rules.find((rule) => rule.selectors.includes('.fx-spellExit[data-form="drop"]'));
    expect(still?.decls.get("animation")).toBe("none");
  });

  it("R10184000 the ghost of another card is left alone: the Spell burns away from its place in the hand", () => {
    try {
      const { hand, layer, exit, boxOf } = droppedSpell("c999");
      expect(boxOf(exit())).toEqual(px(HAND_BOX));
      expect(exit()?.getAttribute("data-form")).toBe("card");
      expect(layer.hasAttribute("data-fx-concealed")).toBe(false);
      expect(hand.getAttribute("data-fx-concealed")).toBe("under");
    } finally {
      setLanding(null);
    }
  });

  it("#3347 a release point of another card moves nothing", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card card-hand";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    setLanding("c999", { x: 640, y: 450 });
    try {
      h.director.play(stage([play("p1", HAND), summon("p1", HAND)]));
    } finally {
      setLanding(null);
    }
    const land = landingBox(ZONE_BOX, HAND_BOX);
    expect(h.root.querySelector<HTMLElement>('[data-fx="hold"]')?.style.getPropertyValue("--fx-dx")).toBe(
      `${HAND_BOX.x + HAND_BOX.width / 2 - (land.x + land.width / 2)}px`,
    );
  });
});

/* R10183000: a played Unit charges before it flies. */
describe("R10183000 one stand-in charges and flies", () => {
  const chargedEntry = (events: GameEvent[]): { entry: AnimationEntry; view: PlayerView } => {
    const shown = withEvents(fullBoardView(), events);
    const [entry] = planEntries(events, shown, false);
    expect(entry).toBeDefined();
    if (entry === undefined) throw new Error("no entry");
    return { entry: { ...entry, charge: { ms: UNIT_CHARGE_MS }, durationMs: entry.durationMs + UNIT_CHARGE_MS }, view: shown };
  };

  it("R10183000 one stand-in charges and flies, and it lands on the dust's beat", () => {
    const { entry, view } = chargedEntry([play("p1", HAND), summon("p1", HAND)]);
    const cues = planStage(entry, view, env());
    const holds = cues.filter((cue) => cue.kind === "hold");
    expect(holds).toHaveLength(1);
    expect(holds[0]).toMatchObject({ chargeMs: UNIT_CHARGE_MS, landMs: slamLandMs(entry, entry.durationMs) });
    expect(holds[0]?.kind === "hold" ? holds[0].landMs : 0).toBe(440);
  });

  it("R10183000 an opponent's charging stand-in is a card back that names no card", () => {
    const { entry, view } = chargedEntry([play("p2", "c99"), summon("p2", "c99", 2)]);
    const cues = planStage(entry, view, env());
    const holds = cues.filter((cue) => cue.kind === "hold");
    expect(holds).toHaveLength(1);
    expect(holds[0]).toMatchObject({ kind: "hold", from: tid("hand-opponent"), chargeMs: UNIT_CHARGE_MS });
    expect(JSON.stringify(cues)).not.toContain("core-019");
    expect(JSON.stringify(cues)).not.toContain("defId");
  });

  it("R10183000 the mounted stand-in carries the charge for its flight", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    const { entry, view } = chargedEntry([play("p1", HAND), summon("p1", HAND)]);
    h.director.play(planStage(entry, view, env()));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(hold?.getAttribute("data-charge")).toBe("true");
    expect(hold?.style.getPropertyValue("--fx-charge-ms")).toBe(`${String(UNIT_CHARGE_MS)}ms`);
  });

  it("R10183000 a charged card face splits into its picture and a whole card that fades", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    render(<CardFace face={faceModel({ defId: "core-019", def: def("core-019"), radiant: false })} layout="full" ownHand />, {
      container: hand,
    });
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    const { entry, view } = chargedEntry([play("p1", HAND), summon("p1", HAND)]);
    h.director.play(planStage(entry, view, env()));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(h.root.querySelectorAll('[data-fx="hold"]')).toHaveLength(1);
    const [picture, frame] = Array.from(hold?.children ?? []);
    expect(picture?.classList.contains("fx-hold-picture")).toBe(true);
    expect(frame?.classList.contains("fx-hold-frame")).toBe(true);
    // The fading card holds everything CardFace draws around its picture; the copy keeps the picture and stats.
    for (const part of [".cf", ".cf-scale", ".cost-gem", ".card-name", ".card-type", ".card-text", ".cf-art-frame"]) {
      expect(frame?.querySelector(part), part).not.toBeNull();
    }
    for (const kept of [".cf-art-frame", ".cf-stats"]) expect(picture?.querySelector(kept), kept).not.toBeNull();
    expect(frame?.querySelector("[data-testid], [aria-label]")).toBeNull();
  });

  it("R10183000 an uncharged face and a charged card back stay one copy", () => {
    const hand = boardElement(`hand-card-${HAND}`, HAND_BOX);
    hand.className = "card";
    render(<CardFace face={faceModel({ defId: "core-019", def: def("core-019"), radiant: false })} layout="full" ownHand />, {
      container: hand,
    });
    boardElement("zone-you-units-3", ZONE_BOX);
    const h = directorHarness();
    const { entry, view } = entryOf([play("p1", HAND), summon("p1", HAND)], 400);
    h.director.play(planStage(entry, view, env()));
    const hold = h.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(hold?.children).toHaveLength(1);
    expect(hold?.querySelector(".fx-hold-picture, .fx-hold-frame")).toBeNull();

    const back = boardElement("hand-opponent", HAND_BOX);
    back.innerHTML = '<div class="card card-back"><span class="card-back-mark"></span></div>';
    place(back.firstElementChild as HTMLElement, HAND_BOX);
    boardElement("zone-opponent-units-2", ZONE_BOX);
    const theirs = directorHarness();
    const charged = chargedEntry([play("p2", "c99"), summon("p2", "c99", 2)]);
    theirs.director.play(planStage(charged.entry, charged.view, env()));
    const opponent = theirs.root.querySelector<HTMLElement>('[data-fx="hold"]');
    expect(opponent?.getAttribute("data-charge")).toBe("true");
    expect(opponent?.children).toHaveLength(1);
    expect(opponent?.querySelector(".card-back")).not.toBeNull();
  });
});

describe("R10182000 the contact", () => {
  const attack: GameEvent = { type: "attackDeclared", attackerId: MINE, targetId: ENEMY, forced: false };

  it("R10182000 the spark and a Ranged shot land on the contact", () => {
    const D = 700;
    const contact = Math.round(FX_LUNGE_CONTACT_AT * D);
    expect(stage([attack], D).find((c) => c.kind === "burst")).toMatchObject({ delayMs: contact });

    const shot = shotCue();
    expect(shot.delayMs).toBe(Math.round(FX_SHOT_LAUNCH_AT * D));
    expect(shot.delayMs + shot.flightMs).toBe(contact);

    function shotCue(): Extract<FxCue, { kind: "shot" }> {
      const view = fullBoardView();
      const units = view.you.units.map((u) => (u?.instanceId === MINE ? { ...u, keywords: [{ kind: "Ranged" as const }] } : u));
      const ranged = { ...view, you: { ...view.you, units } };
      const { entry, view: shown } = entryOf([attack], D, ranged);
      const found = planStage(entry, shown, env()).find((c): c is Extract<FxCue, { kind: "shot" }> => c.kind === "shot");
      if (found === undefined) throw new Error("no shot");
      return found;
    }
  });

  it("R10182000 a lunge in flight keeps its own squeeze when the next entry starts", () => {
    const timers: (() => void)[] = [];
    const queue = createAnimationQueue({ schedule: (fn) => timers.push(fn), reducedMotion: false });
    const view = fullBoardView();
    const utils = render(
      <div className="game">
        <FxLayer queue={queue} view={view} />
      </div>,
    );
    const root = utils.container.querySelector(".game") as HTMLElement;
    const hit: GameEvent = { type: "damage", sourceId: MINE, targetId: ENEMY, amount: 1, combat: true };
    // A budget of 500 ms squeezes the lunge (460 ms of it) and the hit (300 ms) alike.
    queue.configure({ maxBatchMs: 500 });
    act(() => queue.enqueue([attack, hit], view));
    const lunge = readRootVar(root, "--lunge-squeeze");
    expect(Number(lunge)).toBeLessThan(1);
    expect(lunge).toBe(readRootVar(root, "--anim-squeeze"));
    act(() => timers.shift()?.());
    expect(queue.inFlight()?.type).toBe("damage");
    expect(readRootVar(root, "--lunge-squeeze")).toBe(lunge);
    // The attacker home, then the end of the hit.
    act(() => timers.shift()?.());
    act(() => timers.shift()?.());
    expect(readRootVar(root, "--lunge-squeeze")).toBe("");
  });
});

/* R10186000: several copies of one card, landing together. */
describe("R10186000 a wave of copies", () => {
  it("R10186000 every copy of a wave lands on one beat with one shake, each with a stand-in of its own", () => {
    const view = fullBoardView();
    view.opponent.units = [null, null, null, null, null];
    const events = [1, 2, 3, 4].map((lane): GameEvent => ({ ...(summon("p2", `t${String(lane)}`, lane) as Extract<GameEvent, { type: "summoned" }>), sourceId: "maker" }));
    const entries = slamEntries(waveEntries(planEntries(events, view, false)), () => "huge", false);
    const wave = entries[1];
    if (wave === undefined) throw new Error("no wave");
    expect(wave.wave?.count).toBe(3);
    // The anticipation left of the action's budget (SLAM_BURST) holds every copy, not only the first.
    expect(wave.slam?.anticipationMs).toBeGreaterThan(0);
    const holds = planStage(wave, view, env()).filter((cue) => cue.kind === "hold");
    expect(holds.map((cue) => (cue.kind === "hold" ? cue.to : null))).toEqual([2, 3, 4].map((lane) => tid(testid.zone("opponent", "units", lane))));
    const land = slamLandMs(wave, wave.durationMs);
    expect(holds.map((cue) => (cue.kind === "hold" ? cue.landMs : -1))).toEqual([land, land, land]);
    const facts = { ...env(), card: () => ({ rarity: "Common", attack: 20, health: 19, type: "Unit" }) as const };
    const shaken: AnimationEntry = { ...wave, ...(wave.slam === undefined ? {} : { slam: { ...wave.slam, shakePx: UNIT_SLAM.huge.shakePx } }) };
    expect(planFx(shaken, view, facts).filter((cue) => cue.kind === "shake")).toHaveLength(1);
  });
});
