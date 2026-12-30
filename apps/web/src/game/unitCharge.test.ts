// R10183000: a played Unit charges before it flies. The queue owns the beat (R200): the entry's
// `charge` lengthens it by UNIT_CHARGE_MS (damageFeel.ts) ahead of its motion, counted in `leadMs`.

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import {
  chargeEntries,
  createAnimationQueue,
  entranceEntries,
  leadMs,
  planEntries,
  setPieceEntries,
  slamEntries,
  type AnimationQueueOptions,
} from "./animations.ts";
import { UNIT_CHARGE_MS, UNIT_SLAM } from "./damageFeel.ts";
import type { CardLookup } from "./catalog.ts";
import { slamLandMs } from "../fx/cues.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { chargeTierFor, createChargeResolver } from "./unitCharge.ts";

/** 3 + 4 = 7: Small. */
const SMALL: CardLookup = () => ({ name: "Small", type: "Unit", tags: [], text: "", attack: 3, health: 4 });
/** 10 + 10 = 20: Large. */
const LARGE: CardLookup = () => ({ name: "Large", type: "Unit", tags: [], text: "", attack: 10, health: 10 });
/** 20 + 20 = 40: Huge, whose slam hangs already. */
const HUGE: CardLookup = () => ({ name: "Huge", type: "Unit", tags: [], text: "", attack: 20, health: 20 });

const played = (instanceId: string, player: "p1" | "p2" = "p1", over: Partial<Extract<GameEvent, { type: "cardPlayed" }>> = {}): GameEvent => ({
  type: "cardPlayed",
  player,
  instanceId,
  defId: "core-004",
  costPaid: 2,
  ...over,
});
const summoned = (
  instanceId: string,
  player: "p1" | "p2" = "p1",
  over: Partial<Extract<GameEvent, { type: "summoned" }>> = {},
): GameEvent => ({ type: "summoned", player, instanceId, defId: "core-004", row: "units", lane: 3, ...over });
const drawn = (instanceId: string): GameEvent => ({ type: "drawn", player: "p1", instanceId, defId: "core-004" });

/** The pre-batch view: the viewer's card still in hand. */
function handView(instanceId = "c1", defId = "core-004"): PlayerView {
  return baseView({ you: emptySide("p1", { hand: [card({ instanceId, defId })] }) });
}

/** The full queue pipeline for one batch: slam, entrance, set piece, then the charge. */
function charged(
  events: GameEvent[],
  view: PlayerView,
  over: {
    lookup?: CardLookup | null;
    hasEntrance?: (defId: string) => boolean;
    newest?: PlayerView;
    speed?: number;
    reduced?: boolean;
    claim?: boolean;
    rarity?: "Legendary" | "Mythic";
  } = {},
): ReturnType<typeof chargeEntries> {
  const planned = planEntries(events, view, false);
  const slammed = slamEntries(planned, () => "small", false);
  const entranced = entranceEntries(
    slammed,
    (defId) => (defId === "core-004" && over.rarity !== undefined ? { type: "Unit", rarity: over.rarity } : null),
    { seen: new Set() },
  );
  const settled = setPieceEntries(entranced, () => (over.claim === true ? { key: "takeover", holdMs: 1000 } : null), {
    reduced: false,
    bigMoments: "full",
    speed: 1,
  });
  const chargeOf = createChargeResolver(() => over.newest ?? view, () => over.lookup ?? SMALL, over.hasEntrance ?? (() => false));
  return chargeEntries(settled, events, chargeOf, { reduced: over.reduced ?? false, speed: over.speed ?? 1 });
}

describe("R10183000 a Unit played from the hand charges, then flies", () => {
  it("R10183000 a Unit played from the hand charges, then flies: 600 ms, landing at 440", () => {
    expect(UNIT_CHARGE_MS).toBe(200);
    const view = handView();
    const [entry] = charged([played("c1"), summoned("c1")], view);
    expect(entry?.charge).toMatchObject({ ms: UNIT_CHARGE_MS });
    expect(entry?.durationMs).toBe(400 + UNIT_CHARGE_MS);
    expect(leadMs(entry!)).toBe(UNIT_CHARGE_MS);
    expect(slamLandMs(entry!, entry!.durationMs)).toBe(440);
  });

  it("R10183000 a queue without a charge option keeps today's times", () => {
    const view = handView();
    const planned = planEntries([played("c1"), summoned("c1")], view, false);
    expect(planned[0]?.charge).toBeUndefined();
    expect(planned[0]?.durationMs).toBe(400);
  });
});

describe("R10183000 a summoned, cast, cast-on-draw or graveyard Unit does not charge", () => {
  it("R10183000 a lone summoned, a cast entry, a cast on draw or a play from a graveyard does not charge", () => {
    const view = handView();
    expect(charged([summoned("c1")], view)[0]?.charge).toBeUndefined();
    // A cast entry: the same pair under another card's cast.
    const castEvents = [played("c1"), summoned("c1")];
    const cast = planEntries(castEvents, view, false).map((entry) => ({ ...entry, cast: { by: "hidden", ordinal: 1 } as const }));
    expect(chargeEntries(cast, castEvents, () => "small", { reduced: false, speed: 1 })[0]?.charge).toBeUndefined();
    expect(chargeTierFor(cast[0]!, view, SMALL, () => false)).toBeNull();
    // Cast as drawn: the `drawn` right before the play.
    expect(charged([drawn("c1"), played("c1"), summoned("c1")], view)[0]?.charge).toBeUndefined();
    // Played from the graveyard, not the hand (public on the event).
    expect(charged([played("c1", "p1", { from: "graveyard" }), summoned("c1")], view)[0]?.charge).toBeUndefined();
  });

  it("R10183000 anything landing in the backrow moves like a set, never with a charge", () => {
    const view = handView();
    expect(charged([played("c1"), summoned("c1", "p1", { row: "backrow", lane: 1 })], view)[0]?.charge).toBeUndefined();
  });
});

describe("R10183000 a Unit with an entrance, a set piece or an anticipation keeps it and does not charge", () => {
  it("R10183000 an entry with an entrance, a set piece or an anticipation keeps it and does not charge", () => {
    const view = handView();
    const legendary = charged([played("c1"), summoned("c1")], view, { rarity: "Legendary" })[0];
    expect(legendary?.entrance?.tier).toBe("legendary");
    expect(legendary?.charge).toBeUndefined();
    const setPiece = charged([played("c1"), summoned("c1")], view, { claim: true })[0];
    expect(setPiece?.setPiece).toMatchObject({ key: "takeover" });
    expect(setPiece?.charge).toBeUndefined();
    expect(UNIT_SLAM.huge.anticipationMs).toBeGreaterThan(0);
    expect(UNIT_SLAM.massive.anticipationMs).toBeGreaterThan(0);
    expect(charged([played("c1"), summoned("c1")], view, { lookup: HUGE })[0]?.charge).toBeUndefined();
  });

  it("R10183000 a card with an entrance of its own does not charge either", () => {
    const view = handView();
    const chargeOf = createChargeResolver(() => view, () => SMALL, () => true);
    const [entry] = chargeEntries(planEntries([played("c1"), summoned("c1")], view, false), [played("c1"), summoned("c1")], chargeOf, {
      reduced: false,
      speed: 1,
    });
    expect(entry?.charge).toBeUndefined();
  });
});

describe("R10183000 an opponent's hidden Unit charges like a readable one, and a face-down set does not", () => {
  it("R10183000 an opponent's play charges from its hidden hand, readable or behind the sentinel", () => {
    const view = baseView();
    const readable = charged([played("e1", "p2"), summoned("e1", "p2")], view)[0];
    expect(readable?.charge).toMatchObject({ ms: UNIT_CHARGE_MS });
    const hidden = charged([played("e2", "p2", { defId: "hidden" }), summoned("e2", "p2", { defId: "hidden" })], view)[0];
    expect(hidden?.charge).toMatchObject({ ms: UNIT_CHARGE_MS });
    expect(hidden?.charge).toEqual(readable?.charge);
  });

  it("R10183000 a face-down set does not charge, on either seat", () => {
    const mine = handView();
    expect(
      charged([played("c1", "p1", { formerId: "c1" }), summoned("c1", "p1", { row: "backrow", lane: 1 })], mine)[0]?.charge,
    ).toBeUndefined();
    expect(
      charged(
        [played("e1", "p2", { defId: "hidden" }), summoned("e1", "p2", { defId: "hidden", row: "backrow", lane: 1 })],
        baseView(),
      )[0]?.charge,
    ).toBeUndefined();
  });
});

describe("R10183000 speed and the burst budget shrink the charge with its entry", () => {
  function rig(settings: NonNullable<AnimationQueueOptions["settings"]>) {
    const timers: { ms: number; run: () => void }[] = [];
    const view = handView();
    const queue = createAnimationQueue({
      reducedMotion: false,
      schedule: (run, ms) => {
        timers.push({ ms, run });
      },
      settings,
      slamOf: () => "small",
      chargeOf: createChargeResolver(() => view, () => SMALL, () => false),
    });
    return { queue, view };
  }

  it("R10183000 the effects speed divides the charge with its entry", () => {
    const { queue, view } = rig(() => ({ speed: 2, motion: "system", intensity: "normal", bigMoments: "full" }));
    queue.enqueue([played("c1"), summoned("c1")], view);
    // R201 floors every scaled duration at MIN_ENTRY_MS: 200 / 2 would be 100, so the charge holds 120.
    expect(queue.inFlight()?.charge).toMatchObject({ ms: 120 });
    expect(queue.inFlight()?.durationMs).toBe(400 / 2 + 120);
  });

  it("R10183000 the burst budget squeezes the charge with its entry, never pinned", () => {
    const view = baseView({
      you: emptySide("p1", { hand: Array.from({ length: 10 }, (_, at) => card({ instanceId: `c${String(at + 1)}` })) }),
    });
    const events = Array.from({ length: 10 }, (_, at) => [played(`c${String(at + 1)}`), summoned(`c${String(at + 1)}`)]).flat();
    const { queue } = rig(() => ({ speed: 1, motion: "system", intensity: "normal", bigMoments: "full" }));
    queue.enqueue(events, view);
    const first = queue.inFlight();
    expect(first?.durationMs).toBeLessThan(400 + UNIT_CHARGE_MS);
    expect(first?.charge?.ms).toBeLessThan(UNIT_CHARGE_MS);
    // The lead shrinks with the motion: 240 of the entry's time, 80 of it the charge.
    expect(first?.durationMs).toBe(240);
    expect(first?.charge?.ms).toBe(80);
  });
});

describe("R10183000 no charge under reduced motion, effects off or Low graphics", () => {
  it("R10183000 reduced motion and the effects off charge nothing", () => {
    const view = handView();
    expect(charged([played("c1"), summoned("c1")], view, { reduced: true })[0]?.charge).toBeUndefined();
    const timers: { ms: number; run: () => void }[] = [];
    const off = createAnimationQueue({
      reducedMotion: false,
      schedule: (run, ms) => {
        timers.push({ ms, run });
      },
      settings: () => ({ speed: 1, motion: "system", intensity: "off", bigMoments: "full" }),
      slamOf: () => "small",
      chargeOf: createChargeResolver(() => view, () => LARGE, () => false),
    });
    off.enqueue([played("c1"), summoned("c1")], view);
    expect(off.inFlight()?.charge).toBeUndefined();
    expect(off.inFlight()?.durationMs).toBe(400);
  });

  it("R10183000 Low graphics holds the intensity off, so it charges nothing either", () => {
    writeSettings({ lowGraphics: true });
    try {
      const view = handView();
      const low = createAnimationQueue({
        reducedMotion: false,
        schedule: () => undefined,
        slamOf: () => "small",
        chargeOf: createChargeResolver(() => view, () => SMALL, () => false),
      });
      low.enqueue([played("c1"), summoned("c1")], view);
      expect(low.inFlight()?.charge).toBeUndefined();
      expect(low.inFlight()?.durationMs).toBe(400);
    } finally {
      __resetSettingsForTests();
    }
  });
});
