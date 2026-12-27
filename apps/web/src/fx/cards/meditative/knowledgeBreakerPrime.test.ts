// R3405001: Knowledge Breaker Prime's signature (knowledgeBreakerPrime.ts), cue by cue, past what
// signatures.units-b.test.ts holds: his entrance's split mask, light, chalk, ring, stride and shake in Nerd's chalk
// look, every one after his entry's lead (R3405000), the mask mirrored for the landing's seat only when the entrance
// knows both the board and the landing; his Cry's card back into its own backrow zone; the shockwave at the first
// card his Cry removes and at no other, and each removed card's chalk where the board shows it, else at its owner's
// pile (R202), all under his play alone; his gallery fixture; and what his module builds as it loads.

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { describe, expect, it, vi } from "vitest";

import { animTestid, type AnimationEntry } from "../../../game/animations.ts";
import { testid } from "../../../game/contract.ts";
import { baseView, emptySide, fullBoardView, unit } from "../../../test/fixtures.ts";
import { lookOf } from "../../../test/fxPlan.ts";
import { envOf, played, tid } from "../../../test/signatures.ts";
import { frac } from "../../build.ts";
import { FX_CRACK_TAIL_MS, FX_INTENSITY_SCALE, FX_RAYS_TAIL_MS, FX_SLAM_AT } from "../../constants.ts";
import { figureTint } from "../../figures.ts";
import { FLAVOR_LOOKS } from "../../flavors.ts";
import type { FxAnchor, FxCue, FxPlay } from "../../types.ts";
import { ENTRANCE_TRAUMA, FOOT, type CardFxResult, type CardRecipe } from "../recipe.ts";
import { breakerPrime, breakerPrimeFixture, maskSplit } from "./knowledgeBreakerPrime.ts";

const PRIME = "meditative-045-1";
const D = 1000;
const LEAD = 200;
const LANE = 3;
const TGT = testid.zone("you", "units", LANE);
const NORMAL = FX_INTENSITY_SCALE.normal;
const TOP = { x: 0.5, y: 0 };

/** Nerd's chalk sub-look: not Nerd's own. */
const CHALK = lookOf("Nerd/chalk");

const landing = (player: PlayerId): Extract<GameEvent, { type: "summoned" }> => ({ type: "summoned", player, instanceId: "ex", defId: PRIME, row: "units", lane: LANE });
const set = (player: PlayerId): GameEvent => ({ type: "summoned", player, instanceId: "hidden", defId: "hidden", row: "backrow", lane: 2 });
const destroyed = (instanceId: string, owner: PlayerId = "p2"): GameEvent => ({ type: "destroyed", instanceId, defId: "core-008", owner, controller: owner, attack: 1, maxHealth: 1, killerId: null });
const exiled = (instanceId: string, owner: PlayerId = "p2"): GameEvent => ({ type: "exiled", instanceId, defId: "core-008", owner });

/** The opponent's Unit in board slot `k`. */
function foeAt(view: PlayerView, k: number): string {
  const foe = view.opponent.units[k];
  if (foe === undefined || foe === null) throw new Error(`no foe in slot ${String(k)}`);
  return foe.instanceId;
}

/** `recipe`'s answer to every event of each entry, planned as the layer does: the entry remembered, then each of its events. */
function answers(entries: readonly (readonly GameEvent[])[], over: { view?: PlayerView; player?: PlayerId; hook?: FxPlay["hook"]; recipe?: CardRecipe } = {}): (CardFxResult | null)[] {
  const { view = fullBoardView(), player = "p1", hook, recipe = breakerPrime } = over;
  const env = envOf();
  env.memory.remember([played(player, "ex", PRIME)]);
  return entries.flatMap((events) => {
    env.memory.remember([...events]);
    const play = env.memory.resolving();
    if (play === undefined) throw new Error("no play resolves");
    const entry = { events } as unknown as AnimationEntry;
    return events.map((event) => recipe(event, { entry, view, env, D }, hook === undefined ? play : { ...play, hook }));
  });
}

/** His entrance as it plays after `lead`, its stride at `ahead` and its mask wearing `side`. */
function splitAfter(lead: number, side: object, ahead: { x: number; y: number }): FxCue[] {
  const span = D - lead;
  const slam = lead + frac(FX_SLAM_AT, span);
  const pour = lead + frac(0.3, span);
  return [
    { kind: "figure", figure: "maskSplit", at: tid(TGT), tint: figureTint(CHALK), delayMs: lead, durationMs: span + 300, ...side },
    { kind: "rays", tone: "holy", at: tid(TGT), delayMs: pour, durationMs: D - pour + FX_RAYS_TAIL_MS },
    { kind: "burst", preset: CHALK.particle, at: tid(TGT), delayMs: pour, count: 18, spread: "area", power: 1.1, colors: CHALK.colors },
    { kind: "ring", preset: CHALK.particle, at: tid(TGT), delayMs: slam, durationMs: expect.any(Number) as number },
    { kind: "burst", preset: CHALK.particle, at: tid(TGT, ahead), delayMs: slam, count: 24, spread: "ring", power: 1.3, colors: CHALK.colors },
    { kind: "shake", trauma: ENTRANCE_TRAUMA.maskSplit, delayMs: slam },
  ];
}

/** The shockwave out of `from`, for the seat `side`. */
const wave = (from: FxAnchor, side: "you" | "opponent"): FxCue[] => [
  { kind: "figure", figure: "chalkWave", at: from, tint: figureTint(CHALK), delayMs: 0, durationMs: D + 300, side },
  { kind: "ring", preset: CHALK.particle, at: from, delayMs: 0, durationMs: expect.any(Number) as number },
];
const chalk = (at: FxAnchor, spread: "area" | "point"): FxCue => ({ kind: "burst", preset: CHALK.particle, at, delayMs: 0, count: 14, spread, power: 0.9, colors: CHALK.colors });
/** A card the board shows, crumbling. */
const crumbles = (instanceId: string): FxCue[] => {
  const at = tid(testid.card(instanceId));
  return [chalk(at, "area"), { kind: "crack", at, delayMs: 0, durationMs: D + FX_CRACK_TAIL_MS }];
};
const replaced = (...cues: FxCue[]): CardFxResult => ({ cues, row: "replace" });
const HERO = tid(testid.hero("you"));

describe("R3405001 Knowledge Breaker Prime's entrance, cue by cue", () => {
  it("R3405000 his mask splits at his entry's lead and lasts 300 ms past it, light and chalk pour from it 30% into the motion, and at the slam he rings and strides at his zone's top, all in chalk", () => {
    expect(maskSplit({ D, tgt: TGT, intensity: NORMAL, view: fullBoardView(), landing: landing("p1"), leadMs: LEAD })).toEqual(splitAfter(LEAD, { side: "you" }, TOP));
    expect(CHALK.colors).not.toEqual(FLAVOR_LOOKS.Nerd.colors);
  });

  it("R3405001 with no lead, no board and no landing his mask splits at once, faces no seat, and he strides at his zone's top", () => {
    expect(maskSplit({ D, tgt: TGT, intensity: NORMAL })).toEqual(splitAfter(0, {}, TOP));
  });

  it("R3405001 his mask faces the other seat, and he strides at his zone's foot, only when the entrance has both the board and the landing", () => {
    const view = fullBoardView();
    expect(maskSplit({ D, tgt: TGT, intensity: NORMAL, view, landing: landing("p2") })).toEqual(splitAfter(0, { side: "opponent" }, FOOT));
    for (const plan of [{}, { view }, { landing: landing("p2") }]) {
      const cues = maskSplit({ D, tgt: TGT, intensity: NORMAL, ...plan });
      expect(cues[0]).not.toHaveProperty("side");
      expect(cues[4]).toMatchObject({ at: tid(TGT, TOP) });
    }
  });
});

describe("R3405001 Knowledge Breaker Prime's Cry, cue by cue", () => {
  it("R202 a Trap set in his backrow flies there from him as a card back, landing 60% into the entry in a ring of chalk", () => {
    const zone = tid(testid.zone("you", "backrow", 2));
    expect(answers([[set("p1")]])).toEqual([
      replaced(
        { kind: "ghost", from: HERO, to: zone, delayMs: 0, durationMs: 600 },
        { kind: "burst", preset: CHALK.particle, at: zone, delayMs: 600, count: 8, spread: "ring", power: 0.7, colors: CHALK.colors },
      ),
    ]);
  });

  it("R3405001 a Unit's landing, a card set in the other backrow, a lock on his own and a hit are none of his", () => {
    const locked: GameEvent = { type: "locked", player: "p1", row: "backrow", lane: 2 };
    const hit: GameEvent = { type: "damage", sourceId: "ex", targetId: "foe", amount: 1, combat: false };
    expect(answers([[landing("p1")], [set("p2")], [locked], [hit]])).toEqual([null, null, null, null]);
  });

  it("R2797000 under a hook of his, not his play, neither a set nor a removal is his Cry's", () => {
    expect(answers([[set("p1")], [destroyed("hidden")], [exiled("hidden")]], { hook: "death" })).toEqual([null, null, null]);
  });

  it.each([
    ["R3405001 the first card he destroys", destroyed],
    ["R3405001 the first card he exiles on his Radiant face", exiled],
  ])("%s sends the shockwave out from him, once across his Cry's entries, and each card crumbles where it stands", (_name, removed) => {
    const view = fullBoardView();
    const [first, second] = [foeAt(view, 0), foeAt(view, 1)];
    expect(answers([[removed(first)], [removed(second)]], { view })).toEqual([replaced(...wave(HERO, "you"), ...crumbles(first)), replaced(...crumbles(second))]);
  });

  it("R3405001 of one entry's events only its first removal sends the shockwave, past the events before it", () => {
    const view = fullBoardView();
    const [first, second] = [foeAt(view, 0), foeAt(view, 1)];
    expect(answers([[set("p1"), exiled(first), destroyed(second)]], { view }).slice(1)).toEqual([replaced(...wave(HERO, "you"), ...crumbles(first)), replaced(...crumbles(second))]);
  });

  it("R3405001 the other seat's shockwave rolls from its own hero and faces it", () => {
    const view = fullBoardView();
    const foe = foeAt(view, 0);
    expect(answers([[destroyed(foe)]], { view, player: "p2" })).toEqual([replaced(...wave(tid(testid.hero("opponent")), "opponent"), ...crumbles(foe))]);
  });

  it("R202 a card the board does not show crumbles at its owner's Graveyard, or its Exile, with no crack", () => {
    const [, ...rest] = answers([[destroyed("hidden")], [destroyed("hidden")], [exiled("hidden")], [destroyed("gone", "p1")]]);
    expect(rest).toEqual([
      replaced(chalk(tid(animTestid.graveyard("opponent")), "point")),
      replaced(chalk(tid(animTestid.exile("opponent")), "point")),
      replaced(chalk(tid(animTestid.graveyard("you")), "point")),
    ]);
  });
});

describe("R3405001 Knowledge Breaker Prime's gallery fixture", () => {
  const trap = (player: PlayerId): GameEvent => ({ type: "summoned", player, instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 });

  it("R3405001 sets a Trap face down in the playing seat's backrow, then destroys the first Unit across from it", () => {
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "mine", defId: "core-011", attack: 2, maxHealth: 3 }), null, null, null, null] }),
      opponent: emptySide("p2", { hand: { count: 4 }, units: [null, unit("p2", { instanceId: "foe", defId: "core-008", attack: 4, maxHealth: 5 }), null, null, null] }),
    });
    expect(breakerPrimeFixture(view, "ex", "p1")).toEqual([
      trap("p1"),
      { type: "destroyed", instanceId: "foe", defId: "core-008", owner: "p2", controller: "p2", attack: 4, maxHealth: 5, killerId: null },
    ]);
    expect(breakerPrimeFixture(view, "ex", "p2")).toEqual([
      trap("p2"),
      { type: "destroyed", instanceId: "mine", defId: "core-011", owner: "p1", controller: "p1", attack: 2, maxHealth: 3, killerId: null },
    ]);
  });

  it("R3405001 across from an empty board it sets its Trap alone", () => {
    expect(breakerPrimeFixture(baseView(), "ex", "p1")).toEqual([trap("p1")]);
  });
});

describe("R3405001 Knowledge Breaker Prime's signature as a page load builds it", () => {
  it("R3405001 his look, his counts, his stride's edge and the removals his shockwave answers", async () => {
    // All built as the module loads: read from a module loaded inside the test, as scornboi.test.ts does.
    vi.resetModules();
    const fresh = await import("./knowledgeBreakerPrime.ts");
    expect(fresh.maskSplit({ D, tgt: TGT, intensity: NORMAL })).toEqual(splitAfter(0, {}, TOP));
    const view = fullBoardView();
    const foe = foeAt(view, 0);
    for (const removed of [destroyed, exiled]) {
      expect(answers([[removed(foe)]], { view, recipe: fresh.breakerPrime })).toEqual([replaced(...wave(HERO, "you"), ...crumbles(foe))]);
    }
    const [back] = answers([[set("p1")]], { recipe: fresh.breakerPrime });
    expect(back?.cues[1]).toMatchObject({ count: 8, power: 0.7 });
  });
});
