// The mode heard through its own screens (R9967000 to R9967004), a watched fight's too (R9939000, R9939001): the shop's plays and the fights of a lobby of bots, on
// the real module, with a voice channel that talks as long as the recordings do.

import { act, cleanup, render, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type { BgCardView, BgFightView, BgView } from "@jackioh/run";
import { setShips, type SetName } from "@jackioh/shared";

import { HIDDEN_DEF_ID, VOICE_PRIORITY } from "../../audio/constants.ts";
import { createAudioEngine, setAudioEngineForTests } from "../../audio/engine.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "../../audio/settings.ts";
import { SOUND_TABLES } from "../../audio/soundTables.ts";
import { setSoundTablesForTests } from "../../audio/soundTablesLoader.ts";
import { fakeContextFactory, fakeSpeech } from "../../audio/test/fakeAudio.ts";
import type { VoiceKey } from "../../audio/types.ts";
import { entryFor, hookFor, hookLines, voiceKey } from "../../audio/voiceData.ts";
import { lookIdOf } from "../../cards/lookOf.ts";
import { __resetSettingsForTests } from "../../settings/store.ts";
import { FakeSocket } from "../../test/fakeSocket.ts";
import BattlegroundsScreen from "../BattlegroundsScreen.tsx";
import BattlegroundsWatch from "../BattlegroundsWatch.tsx";
import { bgConstants, bgContent, bgEntry } from "../content.ts";
import { playbackOf } from "../playback.ts";
import { shopEvents, tellShopEvents } from "../shop/events.ts";
import { BattlegroundsContext } from "../store.ts";
import { card, playedLobby, shopView, someFights, spectating, testStore, type TestStore, type Watched } from "../test/fixtures.ts";
import { talkingEngine, type Talking } from "../test/talking.ts";
import { FLOOR, LINE_TRAIL_MS } from "./config.ts";
import { useBattlegroundsSound } from "./useBattlegroundsSound.ts";

const TABLE = SOUND_TABLES.cardAudio;
const lineMs: Readonly<Record<string, { ms?: number }>> = SOUND_TABLES.voiceManifest.files;
const SURPRISE_AUDIT = "battlegrounds-061";
const auditId = (): string => Object.values(bgContent().backrow).find((one) => one?.def === SURPRISE_AUDIT)?.id ?? "";

/** Played as the file loads, for all of its tests. */
playedLobby();

let talking: Talking;

/** Every seed the hook draws, so a test's rolls are its own. */
function seeded(seed: number): void {
  vi.spyOn(crypto, "getRandomValues").mockImplementation((into) => {
    if (into instanceof Uint32Array) into[0] = seed;
    return into;
  });
}

beforeEach(() => {
  vi.useFakeTimers();
  setSoundTablesForTests(SOUND_TABLES);
  talking = talkingEngine();
  setAudioEngineForTests(talking.engine);
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  setSoundTablesForTests(null);
  resetAudioSettingsForTests();
  __resetSettingsForTests();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

function mount(view: BgView, fight: BgFightView | null = null, givenMs: number | null = null): TestStore {
  const store = testStore(view, fight);
  store.set({ deadline: givenMs === null ? null : performance.now() + givenMs });
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

type Sees = (watched: Watched, givenMs: number) => void;

const asItsPlayer: Sees = ({ view, fight }, givenMs) => {
  mount(view, fight, givenMs);
};

/** Out of the game themselves (R9939000). */
const onceOut: Sees = (watched, givenMs) => {
  const table = spectating(watched, (watched.view.seat + 1) % watched.view.seats.length);
  const store = testStore(table.view);
  store.set({ ...table, deadline: performance.now() + givenMs });
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
};

/** From the friends tab (R9939001), over its socket. */
const asAFriend: Sees = ({ view, fight }, givenMs) => {
  const sockets: FakeSocket[] = [];
  vi.stubGlobal(
    "WebSocket",
    class extends FakeSocket {
      constructor(url: string, protocols?: string[]) {
        super(url, protocols);
        sockets.push(this);
      }
    },
  );
  render(<BattlegroundsWatch gameId="game" friendId="friend" token="tok" />);
  act(() => {
    const socket = sockets.at(-1);
    if (socket === undefined) throw new Error("no socket");
    socket.open();
    socket.deliver({ type: "watch", view });
    socket.deliver({ type: "clock", now: 0, deadline: givenMs });
    socket.deliver({ type: "watchFight", fight });
  });
};

const wait = (ms: number): void => {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
};

/** The view with `played` in the hand, and the one after it left it for the first lane, or for nowhere if it is a spell. */
function played(which: BgCardView): [held: BgView, out: BgView] {
  const base = shopView();
  const kind = which.id === undefined ? "backrow" : bgEntry(which.id)?.kind;
  const own = {
    ...base.own,
    hand: [],
    ...(kind === "unit" ? { board: [which, ...base.own.board.slice(1)] } : {}),
    ...(kind === "backrow" ? { backrow: [which, ...base.own.backrow.slice(1)] } : {}),
  };
  return [{ ...base, own: { ...base.own, hand: [which] } }, { ...base, own }];
}

/** Plays `which` on the screen, then waits for its line to end. */
function play(store: TestStore, which: BgCardView, waitMs = 4000): void {
  for (const view of played(which)) {
    act(() => {
      store.set({ view });
    });
  }
  wait(waitMs);
}

const cheapUnits = (): string[] =>
  Object.values(bgContent().units).flatMap((unit) => (unit !== undefined && unit.tier < bgConstants().tierMax ? [unit.id] : []));
const topUnit = (): string => {
  const top = Object.values(bgContent().units).find((unit) => unit !== undefined && unit.tier >= bgConstants().tierMax);
  if (top === undefined) throw new Error("no top tier");
  return top.id;
};

describe("R9967000 a card played in the shop", () => {
  it("R9967000 speaks about a third of the time, over the seeds", () => {
    const units = cheapUnits().slice(0, 40);
    let spoken = 0;
    for (const seed of [1, 2, 3, 4, 5]) {
      talking = talkingEngine();
      setAudioEngineForTests(talking.engine);
      const { rerender, unmount } = renderHook(({ view }) => useBattlegroundsSound(view, seed), { initialProps: { view: shopView() } });
      for (const id of units) {
        const [held, out] = played(card(id));
        rerender({ view: held });
        rerender({ view: out });
        tellShopEvents(shopEvents(held, out), out);
        wait(4000);
      }
      spoken += talking.heard.length;
      expect(talking.heard.every(({ line }) => line.startsWith("play"))).toBe(true);
      unmount();
    }
    const share = spoken / (units.length * 5);
    expect(share).toBeGreaterThan(0.24);
    expect(share).toBeLessThan(0.43);
  });

  it("R9967000 always for a Radiant copy, and for a Tier 6 Unit that did not speak last", () => {
    const store = mount(shopView());
    const [id = ""] = cheapUnits();
    for (let n = 0; n < 4; n += 1) play(store, card(id, { radiant: true }));
    expect(talking.heard).toHaveLength(4);
    play(store, card(topUnit()));
    expect(talking.heard).toHaveLength(5);
    play(store, card(topUnit()));
    expect(talking.heard).toHaveLength(5);
  });

  it("R9967000 a Trap armed in the shop speaks to its owner, and one armed unseen says nothing and fetches nothing", () => {
    const store = mount(shopView());
    play(store, card(auditId(), { radiant: true }));
    expect(talking.heard).toMatchObject([{ defId: SURPRISE_AUDIT, line: "cast" }]);
    talking.engine.showCards.mockClear();
    talking.engine.preloadVoices.mockClear();
    const { id: _hidden, ...unseen } = card(auditId(), { radiant: true });
    play(store, unseen);
    expect(talking.heard).toHaveLength(1);
    expect(talking.sfx.at(-1)).toBe("trapSet");
    expect(talking.engine.showCards.mock.calls.flatMap(([cards]) => cards.shown)).toEqual([]);
    expect(talking.engine.preloadVoices.mock.calls.flatMap(([keys]) => keys)).toEqual([]);
  });

  it("R9967001 two played at once: the second waits or stays quiet, and is never spoken over the first", () => {
    const store = mount(shopView());
    // Three lines fit in the time the twelve take, whichever cards the pool holds.
    const quick = cheapUnits().filter((id) => (lineMs[voiceKey(lookIdOf(bgEntry(id)?.entry.def ?? ""), "play")]?.ms ?? Infinity) <= 1300);
    for (const id of quick.slice(0, 12)) play(store, card(id, { radiant: true }), 250);
    wait(5000);
    expect(talking.heard.length).toBeGreaterThan(2);
    expect(talking.heard.length).toBeLessThan(12);
    expect(talking.overlaps).toEqual([]);
  });

  it("R9967001 the shop closing stops its line", () => {
    const store = mount(shopView());
    play(store, card(topUnit()), 50);
    expect(talking.engine.speaking()).toBe(true);
    act(() => {
      store.set({ view: { ...shopView(), phase: "combat" } });
    });
    expect(talking.engine.speaking()).toBe(false);
  });
});

describe("R9967004 the shop's sounds", () => {
  it("R9967004 are heard as the view changes, a coin for gold, and none for a view that says the same", () => {
    const base = shopView();
    const [bought] = base.own.shop.units;
    if (bought === undefined) throw new Error("an empty shop");
    const store = mount(base);
    expect(talking.sfx).toEqual([]);
    act(() => {
      store.set({ view: { ...base } });
    });
    expect(talking.sfx).toEqual([]);
    const shop = { ...base.own.shop, units: base.own.shop.units.slice(1) };
    act(() => {
      store.set({ view: { ...base, own: { ...base.own, hand: [bought], shop } } });
    });
    expect(talking.sfx).toContain("coin");
    expect(talking.heard).toEqual([]);
  });
});

describe("R9967003 what is fetched for the shop", () => {
  it("R9967003 the lines of the viewer's own cards, and none of a card on offer or any unseen one", () => {
    const [hand = "", fielded = ""] = cheapUnits();
    const base = shopView();
    mount({ ...base, own: { ...base.own, hand: [card(hand)], board: [card(fielded), ...base.own.board.slice(1)] } });
    const own = [hand, fielded].map((id) => bgEntry(id)?.entry.def);
    const asked = talking.engine.showCards.mock.calls.map(([cards]) => cards);
    expect(asked.length).toBeGreaterThan(0);
    for (const cards of asked) expect(cards).toEqual({ shown: own, next: [], sets: [], unseen: false });
    const def = own[0] ?? "";
    const keys = new Set(talking.engine.preloadVoices.mock.calls.flatMap(([wanted]) => wanted));
    expect(keys).toEqual(new Set<VoiceKey>(hookLines(TABLE, def, "play").map((line) => voiceKey(def, line))));
  });
});

/**
 * Plays `watched` to its end in `givenMs`, as `sees` shows it; what was said, with the moments its steps ended. The clock lets the page's
 * own work in between: a board that never hears it is busy ends its step over the line that holds it.
 */
async function watch(watched: Watched, givenMs: number, sees: Sees): Promise<{ ends: number[] }> {
  sees(watched, givenMs);
  const ends: number[] = [];
  // To the ms, as each step is drawn: a line may start just after one.
  const steps = new MutationObserver(() => ends.push(performance.now()));
  steps.observe(document.body, { subtree: true, attributeFilter: ["data-step"] });
  // The board stands on once its steps are over, a step past the last.
  const playing = (): boolean => {
    const { step, steps: all } = document.querySelector<HTMLElement>("[data-step]")?.dataset ?? {};
    return Number(step) < Number(all);
  };
  for (let ms = 0; ms < givenMs && playing(); ms += 50) {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(50);
    });
  }
  steps.disconnect();
  ends.push(performance.now());
  return { ends };
}

/** Every card a view of the fight names, by whose lines it speaks. */
function namedIn({ fight }: Watched): Set<string> {
  const playback = playbackOf(fight);
  if (playback.kind !== "steps") throw new Error(playback.kind);
  const names = JSON.stringify(playback.views).match(/"(?:defId|cardId)":"[^"]+"/g) ?? [];
  return new Set(names.map((name) => lookIdOf(name.split('"')[3] ?? "")));
}

const HURRIED_MS = 10_000;

describe("the lines of a fight", () => {
  /** Plays each fight at its ease, and with so little time that its steps are shorter than their lines. */
  async function holdToTheRules(fights: readonly Watched[], sees: Sees): Promise<void> {
    let attacks = 0;
    let endings = 0;
    const watches = [bgConstants().combatSecondsMax * 1000, HURRIED_MS].flatMap((givenMs) => fights.map((watched) => ({ watched, givenMs })));
    for (const [at, { watched, givenMs }] of watches.entries()) {
      seeded(at + 1);
      talking = talkingEngine();
      setAudioEngineForTests(talking.engine);
      const { ends } = await watch(watched, givenMs, sees);
      const named = namedIn(watched);
      expect(talking.overlaps).toEqual([]);
      const asked = talking.engine.showCards.mock.calls.map(([cards]) => cards.unseen);
      expect(asked.length).toBeGreaterThan(0);
      expect(asked.every((unseen) => unseen === false)).toBe(true);
      for (const { defId, line, priority, at: from, ends: until } of talking.heard) {
        expect(defId).not.toBe(HIDDEN_DEF_ID);
        expect(named.has(lookIdOf(defId)), `${defId} ${line}`).toBe(true);
        if (!line.startsWith("attack")) continue;
        if (priority === FLOOR.ending) {
          endings += 1;
          continue;
        }
        attacks += 1;
        const stepEnd = ends.find((end) => end > from) ?? Infinity;
        expect(until, `${defId} ${line}`).toBeLessThanOrEqual(stepEnd + LINE_TRAIL_MS);
      }
      cleanup();
    }
    expect(attacks).toBeGreaterThan(0);
    expect(endings).toBeGreaterThan(0);
    expect(endings).toBeLessThanOrEqual(watches.length);
  }

  const lively = (count: number): Watched[] => someFights().filter(({ fight }) => fight.result.attacks > 2).slice(0, count);

  it("R9967000 no two overlap, no hidden card speaks, an attack's line ends near its step, and the last blow speaks", async () => {
    const fights = lively(8);
    expect(fights.length).toBeGreaterThan(3);
    await holdToTheRules(fights, asItsPlayer);
  }, 120_000);

  it("R9939000 a fight watched once out speaks by the same rules, and sweeps no unseen card's lines", async () => {
    await holdToTheRules(lively(4), onceOut);
  }, 120_000);

  it("R9939001 so does a fight in a friend's game", async () => {
    await holdToTheRules(lively(4), asAFriend);
  }, 120_000);

  it("R9967000 a muted game says nothing, in the shop or in a fight", () => {
    const speech = fakeSpeech();
    const engine = createAudioEngine({
      createContext: fakeContextFactory().create,
      lifecycle: null,
      speech: speech.port,
      lines: TABLE,
      manifest: { ...SOUND_TABLES.voiceManifest, files: {} },
      fetchBytes: () => Promise.reject(new Error("no files here")),
    });
    engine.unlock();
    setAudioEngineForTests(engine);
    const store = mount(shopView());
    writeAudioSettings({ muted: true });
    play(store, card(topUnit()));
    expect(speech.spoken).toHaveLength(0);
    writeAudioSettings({ muted: false });
    play(store, card(topUnit()));
    expect(speech.spoken).toHaveLength(1);
    engine.dispose();
  });
});

describe("every card of the mode has its line", () => {
  const recorded = (def: string, hook: "play" | "attack" | "death" | "cast"): boolean => {
    const voice = hookFor(TABLE, lookIdOf(def), hook)?.voice;
    const lines = hookLines(TABLE, def, hook);
    return voice !== undefined && lines.length > 0 && lines.every((line) => Object.hasOwn(SOUND_TABLES.voiceManifest.files, voiceKey(def, line)));
  };

  it("R9967002 a play, attack and death line for every Unit, and a cast line for all else, each recorded", () => {
    const { units, spells, backrow } = bgContent();
    const missing: string[] = [];
    for (const unit of Object.values(units)) {
      if (unit === undefined) continue;
      // A Token of a set that has not shipped is recorded with its set (R1420).
      const set = CATALOG[unit.def]?.set;
      if (unit.token === true && typeof set === "string" && set !== "Battlegrounds" && !setShips(set as SetName)) continue;
      for (const hook of ["play", "attack", "death"] as const) if (!recorded(unit.def, hook)) missing.push(`${unit.def} ${hook}`);
    }
    for (const other of [...Object.values(spells), ...Object.values(backrow)]) {
      if (other !== undefined && !recorded(other.def, "cast")) missing.push(`${other.def} cast`);
    }
    expect(missing).toEqual([]);
    expect(entryFor(TABLE, "battlegrounds-039-1")?.kind).toBe("unit");
    expect(VOICE_PRIORITY.pickup).toBe(FLOOR.ending);
  });
});
