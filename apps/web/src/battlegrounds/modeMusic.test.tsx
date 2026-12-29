// R9953000: which music plays at each point of a game of Battlegrounds, on the mode's own screens and real fights.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgFightView, BgView } from "@jackioh/run";

import { setMusicPlayerForTests, type MusicPlayer, type MusicRequest } from "../audio/music.ts";
import { MENU_TRACK } from "../audio/musicData.ts";
import { holdMenuMusic } from "../audio/musicScene.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "../audio/settings.ts";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";
import { FakeSocket } from "../test/fakeSocket.ts";
import { settle } from "../test/settle.ts";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import BattlegroundsWatch from "./BattlegroundsWatch.tsx";
import { stingOf } from "./modeMusic.ts";
import { BattlegroundsContext } from "./store.ts";
import { fightWhere, shopView, testStore, type TestStore, type Watched } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

type Recorder = MusicPlayer & { requests: MusicRequest[]; prepared: string[][]; resets: () => number };

function recordingPlayer(): Recorder {
  const requests: MusicRequest[] = [];
  const prepared: string[][] = [];
  let resets = 0;
  return {
    requests,
    prepared,
    resets: () => resets,
    request: (r) => {
      requests.push(r);
    },
    playIntro: () => undefined,
    stopIntro: () => undefined,
    playSting: () => undefined,
    stopSting: () => undefined,
    preloadIntros: () => undefined,
    intro: () => null,
    resetResume: () => {
      resets += 1;
    },
    preload: () => undefined,
    prepare: (ids) => {
      prepared.push([...ids]);
    },
    setBusy: () => undefined,
    current: () => null,
    wanted: () => requests.at(-1)?.track ?? null,
    opponentTurn: () => false,
    log: () => [],
    dispose: () => undefined,
  };
}

let player: Recorder;
let release: () => void;

const now = (): MusicRequest => player.requests.at(-1) ?? { track: null };
const tavern = expect.stringMatching(/^bg-tavern-\d$/) as string;
const combat = expect.stringMatching(/^bg-combat-\d$/) as string;

function show(view: BgView, fight: BgFightView | null = null): TestStore {
  const store = testStore(view, fight);
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

async function change(store: TestStore, changes: Parameters<TestStore["set"]>[0]): Promise<void> {
  act(() => {
    store.set(changes);
  });
  await settle();
}

async function skip(): Promise<void> {
  fireEvent.click(screen.getByTestId(bgTestid.skip));
  await settle();
}

const shop = (round: number, changes: Partial<BgView> = {}): BgView => ({ ...shopView(), round, ...changes });
/** The viewer's seat and how many of the lobby are out, the last seats first. */
const withOut = (view: BgView, count: number): BgView => ({
  ...view,
  seats: view.seats.map((seat, at, all) => ({ ...seat, place: at !== view.seat && at >= all.length - count - (view.seat >= all.length - count ? 1 : 0) ? at + 1 : null })),
});
const won = (fight: BgFightView): boolean => fight.result.winner === fight.side;
const steps = (fight: BgFightView): boolean => fight.result.attacks >= 3;
const inRound = ({ view, fight }: Watched, round: number): Watched => ({ view: { ...view, round }, fight: { ...fight, round } });

beforeAll(async () => {
  await loadSoundTables();
});

beforeEach(() => {
  localStorage.clear();
  resetAudioSettingsForTests();
  player = recordingPlayer();
  setMusicPlayerForTests(player);
  release = holdMenuMusic();
});

afterEach(async () => {
  cleanup();
  await settle();
  release();
  setMusicPlayerForTests(null);
  vi.restoreAllMocks();
});

describe("R9953000 Battlegrounds' music", () => {
  it("R9953000 the hero pick and the first shop share a tavern tune, the fight has its own, and leaving brings the menu's", async () => {
    expect(now().track).toBe(MENU_TRACK);
    const store = show({ ...shop(0), phase: "hero" });
    const first = now();
    expect(first).toMatchObject({ track: tavern, stems: { house: 1, tense: 0 } });
    await change(store, { view: shop(1) });
    expect(now().track).toBe(first.track);

    const watched = inRound(fightWhere((fight) => won(fight) && steps(fight)), 1);
    await change(store, watched);
    expect(now()).toMatchObject({ track: combat, onBeat: true, stems: { pulse: 1, drive: 0, theme: 0, peak: 0 } });
    expect(screen.getByTestId(bgTestid.battle)).toBeTruthy();

    await skip();
    expect(now()).toMatchObject({ track: tavern, intro: "bg-won", onBeat: true });
    expect(now().track).not.toBe(first.track);
    const second = now().track;
    await change(store, { view: shop(2), fight: null });
    expect(now()).toMatchObject({ track: second, intro: null });

    cleanup();
    await settle();
    expect(now().track).toBe(MENU_TRACK);
  });

  it("R9953000 no tune plays two rounds running, and the third round's come round again", async () => {
    const store = show(shop(1));
    const watched = fightWhere(steps);
    const shops: (string | null)[] = [];
    const fights: (string | null)[] = [];
    for (const round of [1, 2, 3, 4]) {
      await change(store, { view: shop(round), fight: null });
      shops.push(now().track);
      await change(store, inRound(watched, round));
      fights.push(now().track);
      await skip();
    }
    for (const played of [shops, fights]) {
      expect(new Set(played.slice(0, 3)).size, played.join()).toBe(3);
      expect(played[3]).toBe(played[0]);
    }
    expect(player.resets()).toBe(1);
  });

  it("R9953000 what comes next is asked for ahead: the fight in the shop, its sting and the next shop in the fight", async () => {
    const store = show(shop(1));
    const watched = inRound(fightWhere((fight) => won(fight) && steps(fight)), 1);
    const [fight] = player.prepared.at(-1) ?? [];
    await change(store, watched);
    expect(now().track).toBe(fight);
    const ahead = player.prepared.at(-1);
    await skip();
    expect(ahead).toEqual([now().intro, now().track]);
  });

  it("R9953001 the fight's layers come in as it builds, and go again by its end", async () => {
    vi.useFakeTimers();
    try {
      const store = show(shop(5));
      await change(store, inRound(fightWhere((fight) => fight.result.attacks >= 8), 5));
      for (let ms = 0; ms < 60_000 && screen.queryByTestId(bgTestid.battle) !== null; ms += 200) {
        act(() => {
          vi.advanceTimersByTime(200);
        });
        await settle();
      }
    } finally {
      vi.useRealTimers();
    }
    const layers = player.requests.filter(({ track }) => track?.startsWith("bg-combat-") === true).map(({ stems }) => Object.values(stems ?? {}).filter((gain) => gain > 0).length);
    const most = Math.max(...layers);
    expect(layers[0]).toBe(1);
    expect(most).toBeGreaterThanOrEqual(3);
    expect(layers.at(-1)).toBeLessThan(most);
    expect(now().track).toEqual(tavern);
  });

  it("R9953000 four or fewer left of more is tenser in the shop and in the fight", async () => {
    const store = show(withOut(shop(9), 3));
    expect(now().stems).toEqual({ house: 1, tense: 0 });
    await change(store, { view: withOut(shop(9), 4) });
    expect(now().stems).toEqual({ house: 0, tense: 1 });
    const { view, fight } = inRound(fightWhere(steps), 9);
    await change(store, { view: withOut(view, 4), fight });
    expect(now().stems).toMatchObject({ pulse: 1, tense: 1 });
    const four = shop(1);
    await change(store, { view: { ...four, seats: four.seats.slice(0, 4) }, fight: null });
    expect(now().stems).toEqual({ house: 1, tense: 0 });
  });

  it("R9953000 the last fight has a sting of its own, once", async () => {
    const lost = fightWhere((fight) => steps(fight) && fight.result.winner !== "draw" && !won(fight) && fight.parts?.left !== undefined);
    const out = { ...lost.fight, parts: { ...lost.fight.parts, left: { armor: 0, health: 0 } } } as BgFightView;
    const store = show(shop(8));
    await change(store, { view: { ...lost.view, round: 8 }, fight: out });
    await skip();
    expect(now()).toMatchObject({ track: tavern, intro: "bg-out" });
    const after = now().track;
    const seats = lost.view.seats.map((seat, at) => (at === lost.view.seat ? { ...seat, place: 5 } : seat));
    await change(store, { view: { ...lost.view, round: 8, seats }, fight: null });
    expect(now()).toMatchObject({ track: after, intro: null, stems: { house: 1, tense: 0 } });

    const winner = fightWhere((fight) => won(fight) && !fight.foe.ghost && fight.parts?.left !== undefined);
    const beaten = { ...winner.fight, parts: { ...winner.fight.parts, left: { armor: 0, health: 0 } } } as BgFightView;
    const two = { ...winner.view, seats: winner.view.seats.map((seat, at) => ({ ...seat, place: at === winner.view.seat || at === winner.fight.foe.seat ? null : 3 })) };
    expect(stingOf(two, beaten)).toBe("bg-first");
    expect(stingOf(winner.view, beaten)).toBe("bg-won");
  });

  it("R9953000 a player who concedes hears that they are out, and one who opens the game at its end does not", async () => {
    const view = shop(6);
    const placed = { ...view, seats: view.seats.map((seat, at) => (at === view.seat ? { ...seat, place: 6 } : seat)) };
    const store = show(view);
    await change(store, { view: placed });
    expect(now()).toMatchObject({ track: tavern, intro: "bg-out" });
    cleanup();
    show(placed);
    expect(now()).toMatchObject({ track: tavern, intro: null });
  });

  it("R9953000 a tie, and a fight seen before a reload, have no sting", async () => {
    const played = fightWhere(steps);
    expect(stingOf(played.view, { ...played.fight, result: { ...played.fight.result, winner: "draw" } })).toBeNull();
    const { view, fight } = fightWhere((one) => won(one) && steps(one));
    show({ ...view, own: { ...view.own, ready: true } }, fight);
    await settle();
    expect(now()).toMatchObject({ track: tavern, intro: null });
  });

  it("R9953000 a reload into a fight plays the fight's tune", async () => {
    const { view, fight } = fightWhere(steps);
    show(view, fight);
    await settle();
    expect(now().track).toEqual(combat);
  });

  it("R9953000 a station changes nothing, and with dynamic music off a fight holds one mix and has no sting", async () => {
    writeAudioSettings({ station: "edm", dynamicMusic: false });
    const store = show(withOut(shop(9), 4));
    expect(now()).toMatchObject({ track: tavern, stems: { house: 1, tense: 0 } });
    const { view, fight } = inRound(fightWhere((one) => won(one) && steps(one)), 9);
    await change(store, { view: withOut(view, 4), fight });
    expect(now()).toMatchObject({ track: combat, stems: { pulse: 1, drive: 1, theme: 1 } });
    await skip();
    expect(now()).toMatchObject({ track: tavern, intro: null });
  });
});

it("R9953000 one who watches a friend's game hears the mode's music, in a fight's board too (R9939001)", async () => {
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
  try {
    render(<BattlegroundsWatch gameId="game" friendId="friend" token="tok" />);
    const [socket] = sockets;
    const watched = fightWhere(steps);
    act(() => {
      socket?.open();
      socket?.deliver({ type: "watch", view: { ...watched.view, phase: "shop" } });
    });
    await settle();
    expect(now().track).toEqual(tavern);
    act(() => {
      socket?.deliver({ type: "watch", view: watched.view });
      socket?.deliver({ type: "watchFight", fight: watched.fight });
    });
    await settle();
    expect(screen.getByTestId(bgTestid.battle)).toBeInTheDocument();
    expect(now().track).toEqual(tavern);
  } finally {
    vi.unstubAllGlobals();
  }
});
