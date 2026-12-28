// R631 (SPEC §10.11 "Music"): the music director follows the viewer's view, switches station at R204's
// moment, opens on a sting. R822000: no themes. R1350, R1351: intros and their cuts; R2722002: a hidden
// card's at its reveal. R3332002: where the intro will not play, its opening stings. R9799000: its cuts.

import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { DEFAULT_AUDIO_SETTINGS, resetAudioSettingsForTests, writeAudioSettings } from "./settings.ts";
import { createAudioEngine } from "./engine.ts";
import { createMusicPlayer, type MusicRequest } from "./music.ts";
import { FakeFetch, fakeContextFactory, settle } from "./test/fakeAudio.ts";
import type { MusicManifest, MusicTrack } from "./types.ts";
import { MUSIC_ROTATION_KEY } from "./constants.ts";
import { LOW_HEALTH_AT, createMusicDirector, rotationFor, type MusicDirector } from "./musicDirector.ts";
import { deferSoundTablesForTests, loadSoundTables, setSoundTablesForTests } from "./soundTablesLoader.ts";
import type { AudioSettings } from "./types.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";

// #4158: the sound tables load lazily; this file reads the shipped ones.
const TABLES = await loadSoundTables();

/** #97 Zephyrs (a Mythic Spell), #96 My Pawn (a Mythic Trap), #50 K-Pop Fanatic (EDM), #4 Gary (Tavern). */
const ZEPHYRS = "core-097";
const MY_PAWN = "core-096";
const CEASELESS_VOID = "core-100";
const K_POP = "core-050";
/** #52 Silly Silas (a Legendary Unit). */
const SILLY_SILAS = "core-052";
/** C+ #37 Wardrum (a Legendary Unit that switches to Epic Orchestral). */
const WARDRUM = "classicplus-037";

type Rig = {
  director: MusicDirector;
  requests: MusicRequest[];
  last(): MusicRequest;
  resets: number;
  preloads: string[][];
  /** R1350: the intros asked for, in order; how many times one was cut; the intros fetched ahead. */
  intros: string[];
  stops: number;
  introPreloads: string[][];
  /** R9799000: how many times a sting was cut. */
  stingStops: number;
  /** R3332002: the stings asked for (an intro cut to its opening), in order. */
  stings: string[];
  /** Every intro, sting and request, in the order the director made them. */
  order: string[];
  settings: AudioSettings;
  setSettings(patch: Partial<AudioSettings>): void;
};

function rig(options: { settings?: Partial<AudioSettings>; rotation?: number; musicKey?: object } = {}): Rig {
  const requests: MusicRequest[] = [];
  const listeners = new Set<(s: AudioSettings) => void>();
  const r: Rig = {
    director: null as unknown as MusicDirector,
    requests,
    last: () => {
      const at = requests.at(-1);
      if (at === undefined) throw new Error("no request yet");
      return at;
    },
    resets: 0,
    preloads: [],
    intros: [],
    stops: 0,
    introPreloads: [],
    stingStops: 0,
    stings: [],
    order: [],
    settings: { ...DEFAULT_AUDIO_SETTINGS, ...options.settings },
    setSettings(patch) {
      r.settings = { ...r.settings, ...patch };
      for (const l of [...listeners]) l(r.settings);
    },
  };
  r.director = createMusicDirector({
    sink: {
      request: (req) => {
        requests.push(req);
        r.order.push(`request ${String(req.track)}`);
      },
      resetResume: () => {
        r.resets += 1;
      },
      preload: (ids) => r.preloads.push([...ids]),
      playIntro: (id) => {
        r.intros.push(id);
        r.order.push(`intro ${id}`);
      },
      playSting: (id) => {
        r.stings.push(id);
        r.order.push(`sting ${id}`);
      },
      stopIntro: () => {
        r.stops += 1;
      },
      stopSting: () => {
        r.stingStops += 1;
      },
      preloadIntros: (ids) => r.introPreloads.push([...ids]),
    },
    settings: () => r.settings,
    subscribeSettings: (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    ...(options.musicKey === undefined ? { rotation: () => options.rotation ?? 0 } : { musicKey: options.musicKey }),
  });
  return r;
}

const opening = (over: Partial<PlayerView> = {}): PlayerView => baseView({ turn: 1, phase: "mulligan", ...over });
const midGame = (over: Partial<PlayerView> = {}): PlayerView => baseView({ turn: 6, ...over });
const withHealth = (health: number, over: Partial<PlayerView> = {}): PlayerView =>
  midGame({ you: emptySide("p1", { hero: { health, armor: 0, powers: [], power: null } }), ...over });

const played = (defId: string, player: "p1" | "p2" = "p1"): GameEvent => ({ type: "cardPlayed", player, instanceId: `i-${defId}`, defId, costPaid: 3 });
const hitOn = (player: "p1" | "p2", amount = 2): GameEvent => ({ type: "damage", sourceId: "u9", targetId: `hero-${player}`, amount, combat: true });

beforeEach(() => {
  vi.useRealTimers();
});

describe("R631 a match's music opens on its station", () => {
  it("R631 the first view of a new match plays the station's sting into this rotation's in-game track", () => {
    const r = rig({ rotation: 1 });
    r.director.onView(opening());
    expect(r.last()).toEqual({ track: "tavern-2", intro: "tavern-start", opponentTurn: false });
    expect(r.resets).toBe(1);
    // The sting and in-game track are asked for; urgency and result stings are fetched ahead.
    expect(r.preloads[0]).toEqual(["tavern-danger", "victory", "defeat", "draw"]);
  });

  it("R631 starts on the station the settings name", () => {
    const r = rig({ settings: { station: "lofi" } });
    r.director.onView(opening());
    expect(r.last()).toMatchObject({ track: "lofi-1", intro: "lofi-start" });
  });

  it("R631 a first view past the first turn (a reconnect) skips the sting", () => {
    const r = rig();
    r.director.onView(midGame());
    expect(r.last()).toEqual({ track: "tavern-1", intro: null, opponentTurn: false });
  });

  it("R631 a board mounted twice on the same first view (StrictMode) moves the rotation once", () => {
    localStorage.removeItem(MUSIC_ROTATION_KEY);
    const first = opening();
    expect(rotationFor(first)).toBe(0);
    expect(rotationFor(first)).toBe(0);
    expect(localStorage.getItem(MUSIC_ROTATION_KEY)).toBe("1");
    expect(rotationFor(opening())).toBe(1);
    localStorage.removeItem(MUSIC_ROTATION_KEY);
  });

  it("R631 later requests carry no sting", () => {
    const r = rig();
    r.director.onView(opening());
    r.director.onView(midGame({ active: "p2" }));
    r.director.settle();
    expect(r.last()).toEqual({ track: "tavern-1", intro: null, opponentTurn: true });
  });
});

describe("R4606000 a remount under the same music key", () => {
  it("R4606000 a remount under the same music key keeps the rotation and asks for no sting", () => {
    localStorage.removeItem(MUSIC_ROTATION_KEY);
    const key = {};
    const first = rig({ musicKey: key });
    first.director.onView(opening());
    expect(first.last()).toEqual({ track: "tavern-1", intro: "tavern-start", opponentTurn: false });
    expect(first.resets).toBe(1);
    expect(localStorage.getItem(MUSIC_ROTATION_KEY)).toBe("1");
    first.director.dispose();
    const second = rig({ musicKey: key });
    second.director.onView(midGame());
    expect(second.last()).toEqual({ track: "tavern-1", intro: null, opponentTurn: false });
    expect(second.resets).toBe(0);
    expect(localStorage.getItem(MUSIC_ROTATION_KEY)).toBe("1");
    second.director.dispose();
    localStorage.removeItem(MUSIC_ROTATION_KEY);
  });

  it("R4606000 a different music key moves the rotation on", () => {
    localStorage.removeItem(MUSIC_ROTATION_KEY);
    const first = rig({ musicKey: {} });
    first.director.onView(opening());
    expect(first.last()).toEqual({ track: "tavern-1", intro: "tavern-start", opponentTurn: false });
    first.director.dispose();
    const second = rig({ musicKey: {} });
    second.director.onView(opening());
    expect(second.last()).toEqual({ track: "tavern-2", intro: "tavern-start", opponentTurn: false });
    expect(localStorage.getItem(MUSIC_ROTATION_KEY)).toBe("2");
    second.director.dispose();
    localStorage.removeItem(MUSIC_ROTATION_KEY);
  });
});

describe("R631 a board that mounts before the sound tables load (#4158)", () => {
  it("R631 asks for no music until the manifest arrives, then opens on the station's sting into this rotation's in-game track", () => {
    const deferred = deferSoundTablesForTests();
    try {
      const r = rig({ rotation: 1 });
      r.director.onView(opening());
      r.director.settle();
      expect(r.requests).toEqual([]);
      deferred.resolve(TABLES);
      expect(r.requests).toEqual([{ track: "tavern-2", intro: "tavern-start", opponentTurn: false }]);
    } finally {
      setSoundTablesForTests(TABLES);
    }
  });
});

describe("R631 the viewer's own turn, health and result", () => {
  it("R631 applies the newest view only when the board settles", () => {
    const r = rig();
    r.director.onView(midGame());
    const before = r.requests.length;
    r.director.onView(midGame({ active: "p2" }));
    expect(r.requests.length).toBe(before);
    r.director.settle();
    expect(r.last().opponentTurn).toBe(true);
  });

  it("R631 the opponent's turn is a mix, and the mulligan is nobody's turn", () => {
    const r = rig();
    r.director.onView(opening({ active: "p2" }));
    expect(r.last().opponentTurn).toBe(false);
    r.director.onView(midGame({ active: "p2", phase: "start" }));
    r.director.settle();
    expect(r.last()).toMatchObject({ track: "tavern-1", opponentTurn: true });
    r.director.onView(midGame({ active: "p1" }));
    r.director.settle();
    expect(r.last()).toMatchObject({ track: "tavern-1", opponentTurn: false });
  });

  it("R631 the viewer's hero at a quarter of HERO_HEALTH plays the urgency track, and recovering ends it", () => {
    expect(LOW_HEALTH_AT).toBe(7);
    const r = rig();
    r.director.onView(withHealth(LOW_HEALTH_AT + 1));
    expect(r.last().track).toBe("tavern-1");
    r.director.onView(withHealth(LOW_HEALTH_AT));
    r.director.settle();
    expect(r.last().track).toBe("tavern-danger");
    r.director.onView(withHealth(LOW_HEALTH_AT + 3));
    r.director.settle();
    expect(r.last().track).toBe("tavern-1");
  });

  it("R631 only the viewer's own hero counts: the opponent at low health changes nothing", () => {
    const r = rig();
    r.director.onView(midGame({ opponent: emptySide("p2", { hero: { health: 2, armor: 0, powers: [], power: null } }) }));
    expect(r.last().track).toBe("tavern-1");
  });

  it("R631 names the result from the viewer's side", () => {
    for (const [winner, track] of [["p1", "victory"], ["p2", "defeat"], ["draw", "draw"]] as const) {
      const r = rig();
      r.director.onView(midGame());
      r.director.onView(midGame({ phase: "over", result: { winner, reason: "hero-death" } }));
      r.director.settle();
      expect(r.last().track, winner).toBe(track);
    }
  });

  it("R8360001 a submitted puzzle has no winner, so the match's music goes on", () => {
    const r = rig();
    r.director.onView(midGame());
    r.director.onView(midGame({ phase: "over", result: { winner: "draw", reason: "puzzle-submitted" } }));
    r.director.settle();
    expect(r.last().track).toBe("tavern-1");
  });
});

describe("R631 station switches", () => {
  it("R631 a card the viewer cannot read switches nothing", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent({ type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 3 }, view);
    expect(r.last().track).toBe("tavern-1");
  });

  it("R631 the viewer's own cast switches their station for the rest of the match", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(K_POP, "p1"), view);
    expect(r.last().track).toBe("edm-1");
    expect(r.preloads.at(-1)).toEqual(["edm-danger"]);
    r.director.onView(withHealth(3));
    r.director.settle();
    expect(r.last().track).toBe("edm-danger");
  });

  it("R631 the opponent's cast switches only the opponent's station", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(K_POP, "p2"), view);
    expect(r.last().track).toBe("tavern-1");
  });

  it("R631 the next match starts on the station the settings name", () => {
    const first = rig();
    first.director.onView(midGame());
    first.director.onEvent(played(K_POP), midGame());
    first.director.dispose();
    const next = rig();
    next.director.onView(opening());
    expect(next.last()).toMatchObject({ track: "tavern-1", intro: "tavern-start" });
  });

  it("R631 changing the station in the settings mid-match moves the music at once", () => {
    const r = rig();
    r.director.onView(midGame());
    r.setSettings({ station: "epic" });
    expect(r.last().track).toBe("epic-1");
  });
});

describe("R822000 no card plays a theme", () => {
  it("R822000 a readable Mythic or Legendary, from either seat, opens its intro and leaves the station's in-game track playing", () => {
    for (const [defId, seat] of [[ZEPHYRS, "p1"], [CEASELESS_VOID, "p2"], [SILLY_SILAS, "p1"]] as const) {
      const r = rig();
      const view = midGame();
      r.director.onView(view);
      r.order.length = 0;
      r.director.onEvent(played(defId, seat), view);
      expect(r.order, defId).toEqual([`intro intro-${defId}`]);
      expect(r.last().track, defId).toBe("tavern-1");
    }
  });

  it("R822000 a Mythic Trap's firing opens its intro and nothing else", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.order.length = 0;
    r.director.onEvent({ type: "trapFired", instanceId: "t1", defId: MY_PAWN, controller: "p1", row: "backrow", lane: 2 }, view);
    expect(r.order).toEqual(["intro intro-core-096"]);
    expect(r.last().track).toBe("tavern-1");
  });

  it("R822000 a Legendary that switches its caster's station (Classic+ #37 Wardrum) opens its intro, then moves to Epic Orchestral", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.order.length = 0;
    r.director.onEvent(played(WARDRUM), view);
    expect(r.order).toEqual(["intro intro-classicplus-037", "request epic-1"]);
  });
});

describe("R631 dynamic music off", () => {
  it("R631 plays the station's in-game track only: no sting, no turn mix, no urgency, no switch", () => {
    const r = rig({ settings: { dynamicMusic: false } });
    r.director.onView(opening({ active: "p2" }));
    expect(r.last()).toEqual({ track: "tavern-1", intro: null, opponentTurn: false });
    const view = withHealth(2, { active: "p2" });
    r.director.onView(view);
    r.director.settle();
    r.director.onEvent(played(ZEPHYRS), view);
    r.director.onEvent(played(K_POP), view);
    expect(r.last()).toEqual({ track: "tavern-1", intro: null, opponentTurn: false });
  });
});

describe("R631 a hotseat hand-over", () => {
  it("R631 plays the arriving seat's own music, with no station carried over", () => {
    const r = rig();
    const p1 = midGame();
    r.director.onView(p1);
    r.director.onEvent(played(K_POP, "p1"), p1);
    expect(r.last().track).toBe("edm-1");
    const p2 = midGame({ viewer: "p2", active: "p2", you: emptySide("p2"), opponent: emptySide("p1") });
    r.director.onView(p2);
    expect(r.last()).toMatchObject({ track: "tavern-1", opponentTurn: false });
    // An event planned against the other seat's view is not this seat's.
    r.director.onEvent(played(K_POP, "p2"), p1);
    expect(r.last().track).toBe("tavern-1");
  });
});

/** Units put onto the field: #52 Silly Silas (played, a Legendary) and C+ #19.1 Top Loser (a token printed Legendary). */
const TOP_LOSER = "classicplus-019-1";
const summonedOf = (defId: string, instanceId: string, row: "units" | "backrow" = "units"): GameEvent => ({ type: "summoned", player: "p1", instanceId, defId, row, lane: 1 });

describe("R2722002 a hidden card opens its intro as it reveals, never as it is set", () => {
  /** Meditative #45 Knowledge Breaker (a Legendary Unit) set face-down by its Cloaked, as each seat reads it. */
  const KNOWLEDGE_BREAKER = "meditative-045";
  const set = (seat: "p1" | "p2"): GameEvent =>
    seat === "p1"
      ? { type: "cardPlayed", player: "p1", instanceId: "c60", defId: KNOWLEDGE_BREAKER, costPaid: 1, formerId: "c56" }
      : { type: "cardPlayed", player: "p1", instanceId: "hidden", defId: "hidden", costPaid: 1 };
  const reveal: GameEvent = { type: "activated", player: "p1", instanceId: "c60", defId: KNOWLEDGE_BREAKER, ability: "reveal" };
  // R2734000: the firing names the card to both seats once it stands face-up, as the reveal does.
  const fired: GameEvent = { type: "trapFired", instanceId: "c60", defId: KNOWLEDGE_BREAKER, controller: "p1", row: "backrow", lane: 2 };
  const viewOf = (seat: "p1" | "p2"): PlayerView => midGame({ viewer: seat, active: "p1" });

  it("R2722002 a Cloaked set opens nothing on either seat, whatever the card's own kind", () => {
    for (const seat of ["p1", "p2"] as const) {
      const r = rig();
      const view = viewOf(seat);
      r.director.onView(view);
      r.director.onEvent(set(seat), view);
      r.director.onEvent({ type: "summoned", player: "p1", instanceId: seat === "p1" ? "c60" : "hidden", defId: seat === "p1" ? KNOWLEDGE_BREAKER : "hidden", row: "backrow", lane: 2 }, view);
      expect(r.intros, seat).toEqual([]);
    }
  });

  it("R2722002 a Cloaked reveal opens its intro once, at the firing each seat's view names, never at its activated", () => {
    for (const seat of ["p1", "p2"] as const) {
      const r = rig();
      const view = viewOf(seat);
      r.director.onView(view);
      r.director.onEvent(set(seat), view);
      r.director.onEvent(reveal, view);
      expect(r.intros, `${seat} at the activated`).toEqual([]);
      r.director.onEvent(fired, view);
      r.director.onEvent({ type: "animated", player: "p1", instanceId: "c60", defId: KNOWLEDGE_BREAKER, backrowLane: 2, unitLane: 2 }, view);
      expect(r.intros, seat).toEqual(["intro-meditative-045"]);
    }
    // A firing a seat reads as the sentinel opens nothing there.
    const r = rig();
    const view = viewOf("p2");
    r.director.onView(view);
    r.director.onEvent(reveal, view);
    r.director.onEvent({ type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p1", row: "backrow", lane: 2 }, view);
    expect(r.intros).toEqual([]);
  });

  it("R2722002 a Cloaked card destroyed unrevealed opens nothing", () => {
    for (const seat of ["p1", "p2"] as const) {
      const r = rig();
      const view = viewOf(seat);
      r.director.onView(view);
      r.director.onEvent(set(seat), view);
      r.director.onEvent({ type: "destroyed", instanceId: "c60", defId: KNOWLEDGE_BREAKER, owner: "p1", controller: "p1", attack: 0, maxHealth: 0, killerId: null }, view);
      r.director.onEvent({ type: "enteredGraveyard", instanceId: "c60", defId: KNOWLEDGE_BREAKER, owner: "p1" }, view);
      expect(r.intros, seat).toEqual([]);
    }
  });
});

describe("R1350 a Legendary's or a Mythic's intro", () => {
  it("R1350 a readable Legendary or Mythic opens its play with its own intro, from either seat", () => {
    for (const seat of ["p1", "p2"] as const) {
      const r = rig();
      const view = midGame();
      r.director.onView(view);
      r.order.length = 0;
      r.director.onEvent(played(ZEPHYRS, seat), view);
      expect(r.intros, seat).toEqual(["intro-core-097"]);
      expect(r.order, seat).toEqual(["intro intro-core-097"]);
    }
  });

  it("R1350 a played Unit opens on its cardPlayed, and its own summoned adds nothing", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(SILLY_SILAS), view);
    r.director.onEvent(summonedOf(SILLY_SILAS, `i-${SILLY_SILAS}`), view);
    expect(r.intros).toEqual(["intro-core-052"]);
  });

  it("R1350 a Unit an effect puts onto the field without playing it (a token) opens on its summoned", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(summonedOf(TOP_LOSER, "t1"), view);
    expect(r.intros).toEqual(["intro-classicplus-019-1"]);
    // A summon to the backrow is a Trap's arrival, which sounds like every Trap's (R203).
    r.director.onEvent(summonedOf(TOP_LOSER, "t2", "backrow"), view);
    expect(r.intros).toHaveLength(1);
  });

  it("R1350 a card behind the sentinel opens nothing, played or summoned", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent({ type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 3 }, view);
    r.director.onEvent(summonedOf("hidden", "hidden"), view);
    r.director.onEvent({ type: "trapFired", instanceId: "t1", defId: "hidden", controller: "p2", row: "backrow", lane: 2 }, view);
    expect(r.intros).toEqual([]);
  });

  it("R1350 a Trap's set opens nothing; its first firing opens its intro, and a firing again does not", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(MY_PAWN), view);
    expect(r.intros).toEqual([]);
    r.director.onEvent({ type: "trapFired", instanceId: "t1", defId: MY_PAWN, controller: "p1", row: "backrow", lane: 2 }, view);
    expect(r.intros).toEqual(["intro-core-096"]);
    const fuse: GameEvent = { type: "trapFired", instanceId: "t5", defId: "classicplus-074", controller: "p1", row: "backrow", lane: 3 };
    r.director.onEvent(fuse, view);
    r.director.onEvent(fuse, view);
    expect(r.intros).toEqual(["intro-core-096", "intro-classicplus-074"]);
  });

  it("R2734000 an opponent's Trap the view names opens its intro on the other seat too", () => {
    // The viewer is p1: p2's My Pawn fired, and the view names it as on its controller's seat.
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent({ type: "trapFired", instanceId: "t9", defId: MY_PAWN, controller: "p2", row: "backrow", lane: 2 }, view);
    expect(r.intros).toEqual(["intro-core-096"]);
  });

  it("R2657001 a Field Trap firing again opens nothing, even for a director that never heard its first firing", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent({ type: "trapFired", instanceId: "t5", defId: "classicplus-074", controller: "p1", row: "backrow", lane: 3, again: true }, view);
    expect(r.intros).toEqual([]);
  });

  it("R1350 a card that is neither Legendary nor Mythic opens nothing", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(K_POP), view);
    expect(r.intros).toEqual([]);
  });

  it("R1350 with dynamic music off no card opens an intro", () => {
    const r = rig({ settings: { dynamicMusic: false } });
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    r.director.onEvent(summonedOf(TOP_LOSER, "t1"), view);
    expect(r.intros).toEqual([]);
  });

  it("R1350 the same card played again asks for its intro again (the player keeps one already playing, R1351)", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    r.director.onEvent({ type: "cardPlayed", player: "p1", instanceId: "i-second", defId: ZEPHYRS, costPaid: 3 }, view);
    expect(r.intros).toEqual(["intro-core-097", "intro-core-097"]);
  });

  it("R1350 fetches the intros of the viewer's own hand ahead, once each", () => {
    const r = rig();
    const view = midGame({ you: emptySide("p1", { hand: [card({ defId: ZEPHYRS }), card({ defId: K_POP }), card({ defId: SILLY_SILAS })] }) });
    r.director.onView(view);
    r.director.settle();
    r.director.settle();
    expect(r.introPreloads).toEqual([["intro-core-097", "intro-core-052"]]);
  });
});

describe("R1351 what cuts an intro short", () => {
  it("R1351 the game's end cuts it", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    const before = r.stops;
    r.director.onView(midGame({ phase: "over", result: { winner: "p1", reason: "hero-death" } }));
    r.director.settle();
    expect(r.stops).toBeGreaterThan(before);
    expect(r.last().track).toBe("victory");
  });

  it("R1351 a hotseat hand-over cuts it, and the arriving seat's own plays open theirs", () => {
    const r = rig();
    const p1 = midGame();
    r.director.onView(p1);
    r.director.onEvent(played(SILLY_SILAS, "p1"), p1);
    const before = r.stops;
    const p2 = midGame({ viewer: "p2", active: "p2", you: emptySide("p2"), opponent: emptySide("p1") });
    r.director.onView(p2);
    expect(r.stops).toBeGreaterThan(before);
    // A Unit the last seat's view saw played is the arriving seat's news only by its own events.
    r.director.onEvent(summonedOf(SILLY_SILAS, `i-${SILLY_SILAS}`), p2);
    expect(r.intros).toEqual(["intro-core-052", "intro-core-052"]);
  });

  it("R1351 turning dynamic music off cuts it", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    const before = r.stops;
    r.setSettings({ dynamicMusic: false });
    expect(r.stops).toBeGreaterThan(before);
  });

  it("R1351 the board leaving cuts it", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    const before = r.stops;
    r.director.dispose();
    expect(r.stops).toBe(before + 1);
  });

  it("R1351 the viewer's hero taking a hit leaves the intro playing", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    const before = r.stops;
    r.director.onEvent(hitOn("p1"), view);
    expect(r.stops).toBe(before);
    expect(r.last().track).toBe("tavern-1");
  });
});

describe("R3332002 a Legendary's or a Mythic's sting is its own intro", () => {
  const firing = (defId: string, instanceId: string): GameEvent => ({ type: "trapFired", instanceId, defId, controller: "p1", row: "backrow", lane: 2 });
  /** A Legendary Unit played, the other seat's Mythic Spell, a Legendary token, a Mythic Trap's firing. */
  const grandPlays = (r: Rig, view: PlayerView): void => {
    r.director.onEvent(played(SILLY_SILAS), view);
    r.director.onEvent(summonedOf(SILLY_SILAS, `i-${SILLY_SILAS}`), view);
    r.director.onEvent(played(ZEPHYRS, "p2"), view);
    r.director.onEvent(summonedOf(TOP_LOSER, "t1"), view);
    r.director.onEvent(firing(MY_PAWN, "t2"), view);
  };
  const GRAND_INTROS = ["intro-core-052", "intro-core-097", "intro-classicplus-019-1", "intro-core-096"];

  it("R3332002 with dynamic music off or the music at zero, a Legendary's and a Mythic's play stings from its own intro", () => {
    for (const settings of [{ dynamicMusic: false }, { music: 0 }, { dynamicMusic: false, music: 0 }]) {
      const where = JSON.stringify(settings);
      const r = rig({ settings });
      const view = midGame();
      r.director.onView(view);
      grandPlays(r, view);
      expect(r.stings, where).toEqual(GRAND_INTROS);
      expect(r.intros, where).toEqual([]);
    }
    // The station switch stays dynamic music's: at zero it still moves, after the sting; off, it does not.
    const quiet = rig({ settings: { music: 0 } });
    quiet.director.onView(midGame());
    quiet.order.length = 0;
    quiet.director.onEvent(played(WARDRUM), midGame());
    expect(quiet.order).toEqual(["sting intro-classicplus-037", "request epic-1"]);
    const off = rig({ settings: { dynamicMusic: false } });
    off.director.onView(midGame());
    off.order.length = 0;
    off.director.onEvent(played(WARDRUM), midGame());
    expect(off.order).toEqual(["sting intro-classicplus-037"]);
  });

  it("R3332002 with dynamic music on and the music above zero, the intro plays whole and no sting is asked for", () => {
    const r = rig();
    const view = midGame();
    r.director.onView(view);
    grandPlays(r, view);
    expect(r.intros).toEqual(GRAND_INTROS);
    expect(r.stings).toEqual([]);
  });

  it("R3332002 R202 a card behind the sentinel, a Trap's set, a firing again and a card below Legendary sting nothing", () => {
    const r = rig({ settings: { dynamicMusic: false } });
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent({ type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 3 }, view);
    r.director.onEvent(summonedOf("hidden", "hidden"), view);
    r.director.onEvent(firing("hidden", "hidden"), view);
    r.director.onEvent(played(MY_PAWN), view);
    r.director.onEvent({ type: "trapFired", instanceId: "t5", defId: "classicplus-074", controller: "p1", row: "backrow", lane: 3, again: true }, view);
    r.director.onEvent(played(K_POP), view);
    expect(r.stings).toEqual([]);
  });

  it("R3332002 fetches the hand's intros ahead with dynamic music off too: a sting is cut from them", () => {
    const r = rig({ settings: { dynamicMusic: false } });
    const view = midGame({ you: emptySide("p1", { hand: [card({ defId: ZEPHYRS }), card({ defId: K_POP }), card({ defId: SILLY_SILAS })] }) });
    r.director.onView(view);
    r.director.settle();
    expect(r.introPreloads).toEqual([["intro-core-097", "intro-core-052"]]);
  });
});

describe("R9799000 what cuts a card's sting short", () => {
  /** Both settings under which a card stings instead of opening its intro (R3332002). */
  const STINGING = [{ dynamicMusic: false }, { music: 0 }] as const;

  it("R9799000 the game's end cuts a sounding sting", () => {
    for (const settings of STINGING) {
      const where = JSON.stringify(settings);
      const r = rig({ settings });
      const view = midGame();
      r.director.onView(view);
      r.director.onEvent(played(ZEPHYRS), view);
      expect(r.stings, where).toEqual(["intro-core-097"]);
      const before = r.stingStops;
      r.director.onView(midGame({ phase: "over", result: { winner: "p1", reason: "hero-death" } }));
      r.director.settle();
      expect(r.stingStops, where).toBeGreaterThan(before);
      // Only dynamic music plays a result track; at zero it is asked for, silent.
      expect(r.last().track, where).toBe("dynamicMusic" in settings ? "tavern-1" : "victory");
    }
  });

  it("R9799000 a hotseat hand-over cuts a sounding sting, and the arriving seat's own plays sting", () => {
    for (const settings of STINGING) {
      const where = JSON.stringify(settings);
      const r = rig({ settings });
      const p1 = midGame();
      r.director.onView(p1);
      r.director.onEvent(played(SILLY_SILAS, "p1"), p1);
      expect(r.stings, where).toEqual(["intro-core-052"]);
      const before = r.stingStops;
      const p2 = midGame({ viewer: "p2", active: "p2", you: emptySide("p2"), opponent: emptySide("p1") });
      r.director.onView(p2);
      expect(r.stingStops, where).toBeGreaterThan(before);
      r.director.onEvent(summonedOf(SILLY_SILAS, `i-${SILLY_SILAS}`), p2);
      expect(r.stings, where).toEqual(["intro-core-052", "intro-core-052"]);
    }
  });

  it("R9799000 with dynamic music off, the board settling or a sound setting changing leaves the sting playing", () => {
    const r = rig({ settings: { dynamicMusic: false } });
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    expect(r.stings).toEqual(["intro-core-097"]);
    const before = r.stingStops;
    r.director.settle();
    r.setSettings({ sfx: 0.3 });
    r.director.onView(midGame({ active: "p2" }));
    r.director.settle();
    expect(r.stingStops).toBe(before);
  });

  it("R9799000 a submitted puzzle leaves the sting playing", () => {
    const r = rig({ settings: { dynamicMusic: false } });
    const view = midGame();
    r.director.onView(view);
    r.director.onEvent(played(ZEPHYRS), view);
    expect(r.stings).toEqual(["intro-core-097"]);
    const before = r.stingStops;
    r.director.onView(midGame({ phase: "over", result: { winner: "draw", reason: "puzzle-submitted" } }));
    r.director.settle();
    expect(r.stingStops).toBe(before);
  });
});

describe("R4363000 the music prefetch waits while the browser asks to save data", () => {
  /** Tavern station tracks plus one card intro, as in music.test.ts. */
  function loop(over: Partial<MusicTrack> = {}): MusicTrack {
    return { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: true, intro: 0, duration: 19.5, loopStart: 3, loopEnd: 19, handoff: null, ...over };
  }

  const MANIFEST: MusicManifest = {
    version: 1,
    format: "test",
    files: {
      "tavern-1": loop(),
      "tavern-danger": loop(),
      victory: loop(),
      defeat: loop(),
      draw: loop(),
      "intro-a": { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: false, intro: 4, duration: 5, loopStart: null, loopEnd: null, handoff: 4 },
    },
  };

  it("R4363000 a game view under Save-Data fetches no background music, then drains and still stings on demand", async () => {
    writeAudioSettings({ muted: false, music: 0.5, sfx: 0.8 });
    const factory = fakeContextFactory({ decodedSeconds: 30 });
    const engine = createAudioEngine({ createContext: factory.create, speech: null, visibility: () => "visible" });
    const fetch = new FakeFetch();
    let saving = true;
    const player = createMusicPlayer({ engine: () => engine, manifest: MANIFEST, fetchBytes: fetch.fetchBytes, focus: null, saveData: () => saving });
    const director = createMusicDirector({
      sink: player,
      manifest: MANIFEST,
      cards: { "core-097": { intro: "intro-a" } },
      settings: () => ({ ...DEFAULT_AUDIO_SETTINGS }),
      subscribeSettings: () => () => {},
      rotation: () => 0,
    });
    try {
      engine.unlock();
      await settle();
      const view = midGame({ you: emptySide("p1", { hand: [card({ defId: "core-097" })] }) });
      director.onView(view);
      director.settle();
      await settle();
      // The current track still downloads on demand; nothing in the background does.
      expect(fetch.urls()).toContain("/audio/music/tavern-1.m4a?v=x");
      expect(fetch.urls().filter((u) => u.includes("tavern-danger") || u.includes("victory") || u.includes("intro-a"))).toEqual([]);

      saving = false;
      player.setBusy(true);
      player.setBusy(false);
      await settle();
      expect(fetch.urls()).toContain("/audio/music/tavern-danger.m4a?v=x");
      expect(fetch.urls()).toContain("/audio/music/intro-a.m4a?v=x");

      director.onEvent(played("core-097"), view);
      await settle();
      expect(player.log().filter((e) => e.kind === "start").map((e) => e.track)).toContain("intro-a");
    } finally {
      director.dispose();
      player.dispose();
      engine.dispose();
      resetAudioSettingsForTests();
    }
  });
});
