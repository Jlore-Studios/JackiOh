// Audio as the integration branch wires it into Game (https://github.com/Jlore-Studios/JackiOh/blob/2c11d3a71f9472aadf1f5d75be0ef3a601e8dc3b/docs/polish/reference.md, "audio x cards"): the
// board's `CatalogContext` reaches the sound director (a card behind the sentinel keeps plain sounds, R203), and a voice line holding the channel marks the
// board `data-speaking`, the attribute practice's pacing holds the AI on (SPEC §9.9). R3332002: a
// Legendary's or Mythic's sting is its own intro (every one in the catalog has one), played whole or cut
// to its opening, so the board's catalog reaches the director in each card's thud instead.

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";

import { HIDDEN_DEF_ID } from "./constants.ts";
import { setAudioEngineForTests } from "./engine.ts";
import { setMusicPlayerForTests, type MusicPlayer } from "./music.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "./settings.ts";
import { loadSoundTables } from "./soundTablesLoader.ts";
import { fakeAudioEngine, fakeScope, type FakeAudioEngine } from "./test/fakeAudio.ts";
import type { AudioEngine, SfxId, SfxParams } from "./types.ts";
import { useEmotes, type EmotesApi } from "../emotes/useEmotes.ts";
import { durationFor } from "../game/animations.ts";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import Game from "../game/Game.tsx";
import { baseView, emptySide, unit, withEvents } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";

// #4158: the sound tables load lazily; this file reads the shipped ones.
await loadSoundTables();

type SpeakingEngine = FakeAudioEngine & { say(on: boolean): void };

/** A stand-in for the singleton that records every cue and speaks when told to. */
function speakingEngine(): SpeakingEngine {
  let speaking = false;
  const listeners = new Set<() => void>();
  return {
    ...fakeAudioEngine({
      contextsCreated: vi.fn<AudioEngine["contextsCreated"]>(() => 1),
      speaking: vi.fn<AudioEngine["speaking"]>(() => speaking),
      subscribeSpeaking: vi.fn<AudioEngine["subscribeSpeaking"]>((listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      }),
    }),
    say(on) {
      speaking = on;
      for (const listener of [...listeners]) listener();
    },
  };
}

const lookup = lookupFromDefs(CATALOG);

function game(view: PlayerView, withCatalog: boolean): ReactElement {
  const board = <Game view={view} legal={[]} onAction={() => undefined} />;
  return withCatalog ? <CatalogContext.Provider value={lookup}>{board}</CatalogContext.Provider> : board;
}

/** Feeds one burst of events to a mounted Game and lets the runner play all of it. */
function play(events: GameEvent[], withCatalog = true): void {
  const first = baseView();
  const { rerender } = render(game(first, withCatalog));
  rerender(game(withEvents(first, events), withCatalog));
  act(() => {
    vi.advanceTimersByTime(10_000);
  });
}

/** The sfx cues the mounted boards' scopes accepted (R5633000: the director sends through the board's scope, never straight to the engine). */
function boardSfx(engine: SpeakingEngine, id: SfxId): (SfxParams | undefined)[] {
  return engine.scope.mock.results.flatMap((result) => {
    const scope = result.value as ReturnType<typeof fakeScope> | undefined;
    if (scope === undefined) return [];
    return scope.playSfx.mock.calls.filter((call) => call[0] === id).map((call) => call[1]);
  });
}

const summoned = (defId: string, instanceId = "u9"): GameEvent => ({
  type: "summoned",
  player: "p1",
  instanceId,
  defId,
  row: "units",
  lane: 2,
});

/** #52 and #100: a Legendary and a Mythic Unit. #95 a Call to Chaos Spell, #93 a Field Spell. */
const LEGENDARY_UNIT = "core-052";
const MYTHIC_UNIT = "core-100";

/** R3332002: a music player that records the intros and stings the board's music director asks for, and plays nothing. */
function recordingMusic(): MusicPlayer & { intros: string[]; stings: string[] } {
  const intros: string[] = [];
  const stings: string[] = [];
  return {
    intros,
    stings,
    request: () => undefined,
    playIntro: (id) => {
      intros.push(id);
    },
    stopIntro: () => undefined,
    playSting: (id) => {
      stings.push(id);
    },
    stopSting: () => undefined,
    preloadIntros: () => undefined,
    intro: () => intros.at(-1) ?? null,
    resetResume: () => undefined,
    preload: () => undefined,
    setBusy: () => undefined,
    current: () => null,
    wanted: () => null,
    opponentTurn: () => false,
    log: () => [],
    dispose: () => undefined,
  };
}

let engine: SpeakingEngine;
let music: ReturnType<typeof recordingMusic>;

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
  resetAudioSettingsForTests();
  engine = speakingEngine();
  setAudioEngineForTests(engine);
  music = recordingMusic();
  setMusicPlayerForTests(music);
});

afterEach(() => {
  cleanup();
  setAudioEngineForTests(null);
  setMusicPlayerForTests(null);
  resetAudioSettingsForTests();
  vi.useRealTimers();
  localStorage.clear();
});

describe("the board's catalog reaches the sound director", () => {
  it("the fixtures are what they say: #52 a Legendary Unit and #100 a Mythic one", () => {
    expect([CATALOG[LEGENDARY_UNIT]?.type, CATALOG[LEGENDARY_UNIT]?.rarity]).toEqual(["Unit", "Legendary"]);
    expect([CATALOG[MYTHIC_UNIT]?.type, CATALOG[MYTHIC_UNIT]?.rarity]).toEqual(["Unit", "Mythic"]);
  });

  it("R3332002 a Legendary unit and a Mythic enter on their own intros, not the shared sting, as their entries start", () => {
    play([summoned(LEGENDARY_UNIT, "u1"), summoned(MYTHIC_UNIT, "u2")]);
    expect(boardSfx(engine, "entrance")).toEqual([]);
    expect(music.intros).toEqual([`intro-${LEGENDARY_UNIT}`, `intro-${MYTHIC_UNIT}`]);
    // The catalog reached the director: #52's thud carries its family (#100's tag, Terminus, has none).
    expect(boardSfx(engine, "summon").map((params) => params?.timbre)).toEqual(["human", undefined]);
  });

  it("R3332002 the sting starts with its summon's entry, with the rays, not when the view arrives", () => {
    const first = baseView();
    const { rerender } = render(game(first, true));
    rerender(game(withEvents(first, [{ type: "turnStarted", player: "p1", turn: 3 }, summoned(LEGENDARY_UNIT)]), true));
    expect(music.intros, "the turn banner is still animating").toEqual([]);
    expect(boardSfx(engine, "summon"), "the turn banner is still animating").toEqual([]);
    act(() => {
      vi.advanceTimersByTime(durationFor("turnStarted", false));
    });
    expect(music.intros).toEqual([`intro-${LEGENDARY_UNIT}`]);
    expect(boardSfx(engine, "summon")).toHaveLength(1);
  });

  it("R3332002 with dynamic music off, a Legendary's sting is its intro's opening, still no shared one", () => {
    writeAudioSettings({ dynamicMusic: false });
    play([summoned(LEGENDARY_UNIT, "u1"), summoned(MYTHIC_UNIT, "u2")]);
    expect(music.stings).toEqual([`intro-${LEGENDARY_UNIT}`, `intro-${MYTHIC_UNIT}`]);
    expect(music.intros).toEqual([]);
    expect(boardSfx(engine, "entrance")).toEqual([]);
  });

  it("a unit's thud carries its family: #52 is a Human", () => {
    play([summoned(LEGENDARY_UNIT)]);
    expect(boardSfx(engine, "summon").at(-1)).toMatchObject({ timbre: "human" });
  });

  it("a cast spell rings in its family's chimes: Call to Chaos, and a Field Spell's own", () => {
    play([
      { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-095", costPaid: 3 },
      { type: "cardPlayed", player: "p1", instanceId: "c2", defId: "core-093", costPaid: 3 },
    ]);
    expect(boardSfx(engine, "spell")).toEqual([{ timbre: "chaos" }, { timbre: "field" }]);
  });

  it("with no catalog on the board every card keeps its plain sounds", () => {
    play([summoned(LEGENDARY_UNIT)], false);
    expect(boardSfx(engine, "entrance")).toEqual([]);
    expect(boardSfx(engine, "summon").every((params) => params?.timbre === undefined)).toBe(true);
  });

  it("R506 R3332002 through the board: a token that prints Legendary enters on its own intro, and the new tags' families reach the director", () => {
    play([
      summoned("classicplus-073-1", "u1"),
      summoned("classicplus-012", "u2"),
      { type: "cardPlayed", player: "p1", instanceId: "c3", defId: "classic-016", costPaid: 1 },
    ]);
    expect(boardSfx(engine, "entrance")).toEqual([]);
    expect(music.intros).toEqual(["intro-classicplus-073-1", "intro-classicplus-012"]);
    expect(boardSfx(engine, "summon").map((params) => params?.timbre)).toContain("pancake");
    expect(boardSfx(engine, "spell")).toContainEqual({ timbre: "book" });
  });

  it("R203 a unit behind the sentinel gets no sting and no family, whatever the catalog holds", () => {
    play([summoned(HIDDEN_DEF_ID)]);
    expect(boardSfx(engine, "entrance")).toEqual([]);
    expect(boardSfx(engine, "summon").every((params) => params?.timbre === undefined)).toBe(true);
  });
});

describe("R5633000 a board that leaves cuts what it started", () => {
  /** The scope the mounted board opened: the single `scope()` call `useGameAudio` makes. */
  function boardScope(): ReturnType<typeof fakeScope> {
    expect(engine.scope).toHaveBeenCalledTimes(1);
    const value = engine.scope.mock.results[0]?.value as ReturnType<typeof fakeScope> | undefined;
    if (value === undefined) throw new Error("the board opened no scope");
    return value;
  }

  function EmoteBoard({ apiRef }: { apiRef: { current: EmotesApi | null } }): ReactElement {
    const api = useEmotes({ engine: null, you: "p1" });
    apiRef.current = api;
    return <Game view={baseView()} legal={[]} onAction={() => undefined} emotes={api} />;
  }

  it("R5633000 unmounting a Game mid-line stops the line and cuts its emote line", () => {
    const first = baseView();
    const { unmount, rerender } = render(game(first, true));
    rerender(game(withEvents(first, [summoned(LEGENDARY_UNIT, "u1")]), true));
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    const scope = boardScope();
    // The director's cues went through the board's scope, never straight to the engine.
    expect(scope.playSfx).toHaveBeenCalled();
    expect(scope.playVoice).toHaveBeenCalled();

    unmount();
    expect(scope.close).toHaveBeenCalled();
  });

  it("R5633000 an emote line spoken on the board is cut when the board unmounts", () => {
    const apiRef: { current: EmotesApi | null } = { current: null };
    const { unmount } = render(<EmoteBoard apiRef={apiRef} />);
    const scope = boardScope();
    const api = apiRef.current;
    if (api === null) throw new Error("no emotes api");

    act(() => {
      expect(api.receive("p2", "greetings")).toBe(true);
    });
    expect(scope.playVoice).toHaveBeenCalled();
    const calls = scope.playVoice.mock.calls.length;

    unmount();
    expect(scope.close).toHaveBeenCalled();
    // The board is gone, so a later show plays through nothing.
    act(() => {
      api.receive("p2", "thanks");
    });
    expect(scope.playVoice.mock.calls.length).toBe(calls);
  });

  it("R5633000 unmounting a silent board stops nothing", () => {
    const { unmount } = render(<Game view={baseView()} legal={[]} onAction={() => undefined} silent />);
    act(() => {
      vi.advanceTimersByTime(1_000);
    });
    expect(engine.scope).not.toHaveBeenCalled();
    unmount();
    expect(engine.scope).not.toHaveBeenCalled();
  });

  it("R5633000 a pick-up plays through the board's scope, and unmounting the board right after it leaves the next board without data-speaking", () => {
    const scopes: ReturnType<typeof fakeScope>[] = [];
    engine.scope.mockImplementation(() => {
      const scope = fakeScope();
      let spoke = false;
      scope.playPickup.mockImplementation(() => {
        spoke = true;
        engine.say(true);
        return true;
      });
      scope.close.mockImplementation(() => {
        if (spoke) engine.say(false);
      });
      scopes.push(scope);
      return scope;
    });
    // The bug: an unscoped line no close cuts.
    engine.playPickup.mockImplementation(() => {
      engine.say(true);
      return true;
    });
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1", defId: "core-066" }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1", defId: "core-055" }), null, null, null, null] }),
    });
    const legal: readonly ActionBody[] = [
      { type: "attack", attackerId: "u1", targetId: "e1" },
      { type: "attack", attackerId: "u1", targetId: "hero-p2" },
    ];
    const { unmount } = render(<Game view={view} legal={legal} onAction={() => undefined} />);
    fireEvent.click(screen.getByTestId("card-u1"));
    expect(screen.getByTestId("game")).toHaveAttribute("data-speaking", "true");

    const first = must(scopes[0], "the first board's scope");
    unmount();
    expect(first.close).toHaveBeenCalled();
    render(game(baseView(), true));
    expect(screen.getByTestId("game")).not.toHaveAttribute("data-speaking");
    expect(first.playPickup).toHaveBeenCalledWith("core-066");
    expect(engine.playPickup).not.toHaveBeenCalled();
  });
});

describe("data-speaking follows the voice channel", () => {
  it("the board carries data-speaking exactly while a line holds the channel", () => {
    render(game(baseView(), true));
    const board = screen.getByTestId("game");
    expect(board).not.toHaveAttribute("data-speaking");

    act(() => {
      engine.say(true);
    });
    expect(board).toHaveAttribute("data-speaking", "true");

    act(() => {
      engine.say(false);
    });
    expect(board).not.toHaveAttribute("data-speaking");
  });

  it("a Game unmounted mid-line stops listening", () => {
    const { unmount } = render(game(baseView(), true));
    expect(engine.subscribeSpeaking).toHaveBeenCalled();
    unmount();
    expect(() => {
      engine.say(true);
    }).not.toThrow();
  });
});
