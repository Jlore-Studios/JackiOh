// A round's fight on screen: the board step by step, Skip, the damage's sum and what is said when this engine disagrees
// with the host's (R9261000, R9261001). The fights are those of a lobby of bots, on the real module.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { getAudioEngine } from "../audio/engine.ts";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";
import { testid } from "../game/contract.ts";
import { logLines } from "../game/logLines.ts";
import { resetLocaleForTests } from "../i18n/i18n.ts";
import * as clientErrors from "../net/clientErrors.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import BattlegroundsScreen from "./BattlegroundsScreen.tsx";
import { COMBAT_SEEN_MS, COMBAT_STILL_MS } from "./config.ts";
import { bgConstants } from "./content.ts";
import { playbackOf } from "./playback.ts";
import { BattlegroundsContext, type BgTable } from "./store.ts";
import { everyFight, fightFrom, fightWhere, playedLobby, shopView, someFights, spectating, testStore, type TestStore, type Watched } from "./test/fixtures.ts";
import { bgTestid } from "./testids.ts";

/** Played as the file loads, for all of its tests. */
playedLobby();

function show({ view, fight }: Watched, table: Partial<BgTable> = {}): TestStore {
  const store = testStore(view, fight);
  store.set(table);
  render(
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen />
    </BattlegroundsContext.Provider>,
  );
  return store;
}

/** Shorter than any step is shown for. */
const TICK_MS = 100;

const at = (testId: string): HTMLElement => screen.getByTestId(testId);
const wait = (ms: number): void => {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
};
/** What the sum shows: each part's tier, and the damage. */
const shown = (): { parts: number[]; damage: number } => ({
  parts: [...at(bgTestid.sum).querySelectorAll<HTMLElement>("[data-part]")].map((part) => Number(part.querySelector(".bg-tier-star")?.textContent)),
  damage: Number(at(bgTestid.damage).textContent),
});
const won = (watched: Watched): boolean => watched.fight.result.winner === watched.fight.side;

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  window.localStorage.clear();
  __resetSettingsForTests();
  resetLocaleForTests();
});

describe("the fight on screen", () => {
  it("R9262004 draws each side's Battlegrounds hero, a ghost's too, and no default portrait", () => {
    const heroes = ({ view, fight }: Watched): (string | undefined)[] => [view.seats[view.seat]?.hero, view.seats[fight.foe.seat]?.hero];
    for (const ghost of [false, true]) {
      const watched = everyFight().find((one) => new Set(heroes(one)).size === 2);
      if (watched === undefined) throw new Error("no such fight");
      show({ ...watched, fight: { ...watched.fight, foe: { ...watched.fight.foe, ghost } } });
      const drawn = [...at(bgTestid.battle).querySelectorAll<HTMLElement>(".hero-portrait")];
      expect(drawn).toHaveLength(2);
      for (const portrait of drawn) expect(portrait.dataset["portrait"]).toBeUndefined();
      // #9951: a portrait of their own, not their card's picture.
      expect(drawn.map((portrait) => portrait.querySelector("[data-portrait-art]")?.getAttribute("data-portrait-art")).sort()).toEqual([...heroes(watched)].sort());
      for (const portrait of drawn) expect(portrait.querySelector(".hero-portrait-art .cf-art")).toBeNull();
      const [one, other] = drawn.map((portrait) => portrait.querySelector(".hero-portrait-art")?.innerHTML);
      expect(one).toBeTruthy();
      expect(one).not.toBe(other);
      cleanup();
    }
  });

  it("R9261000 plays every step in the time it has, then shows the damage and waits", () => {
    const store = show(fightWhere((fight) => fight.parts !== undefined && fight.result.attacks === 4));
    const steps = Number(at(bgTestid.battle).dataset["steps"]);
    expect(steps).toBeGreaterThan(2);
    const seen = new Set<string>();
    for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && screen.queryByTestId(bgTestid.next) === null; ms += TICK_MS) {
      seen.add(at(bgTestid.battle).dataset["step"] ?? "");
      wait(TICK_MS);
    }
    // Every step, and then the one past the last while its damage is told on the same board.
    expect([...seen]).toEqual(Array.from({ length: steps + 1 }, (_, step) => String(step)));
    expect(at(bgTestid.fight).dataset["whole"]).toBeUndefined();
    wait(COMBAT_SEEN_MS * 10);
    expect(store.nexts()).toBe(0);
    fireEvent.click(at(bgTestid.next));
    expect(store.nexts()).toBe(1);
    expect(at(bgTestid.battle).textContent).toContain("Waiting for the others");
  });

  it("R9261000 a deadline the host set ends the playback before it", () => {
    const watched = fightWhere((fight) => fight.result.attacks > 5);
    const store = testStore(watched.view, watched.fight);
    const given = 3000;
    store.set({ deadline: performance.now() + given });
    render(
      <BattlegroundsContext.Provider value={store}>
        <BattlegroundsScreen />
      </BattlegroundsContext.Provider>,
    );
    for (let ms = 0; ms < given; ms += TICK_MS) wait(TICK_MS);
    const battle = at(bgTestid.battle);
    expect(battle.dataset["step"]).toBe(battle.dataset["steps"]);
    expect(battle.dataset["stage"]).toBe("told");
    expect(at(bgTestid.fight)).toBeInTheDocument();
  });

  it("R9261000 Skip shows the damage, then says it was seen, once", () => {
    const store = show(fightWhere((fight) => fight.parts?.left !== undefined));
    fireEvent.click(at(bgTestid.skip));
    expect(at(bgTestid.battle).dataset["step"]).toBe(at(bgTestid.battle).dataset["steps"]);
    expect(at(bgTestid.fight).dataset["whole"]).toBe("true");
    expect(at(bgTestid.damage)).toBeInTheDocument();
    expect(at(bgTestid.next)).toHaveFocus();
    expect(store.nexts()).toBe(0);
    wait(COMBAT_SEEN_MS - 1);
    expect(store.nexts()).toBe(0);
    wait(1);
    expect(store.nexts()).toBe(1);
    wait(COMBAT_SEEN_MS * 2);
    expect(store.nexts()).toBe(1);

    cleanup();
    const sooner = show(fightWhere((fight) => fight.parts !== undefined));
    fireEvent.click(at(bgTestid.skip));
    fireEvent.click(at(bgTestid.next));
    wait(COMBAT_SEEN_MS * 2);
    expect(sooner.nexts()).toBe(1);

    cleanup();
    const left = show(fightWhere((fight) => fight.parts !== undefined));
    fireEvent.click(at(bgTestid.skip));
    cleanup();
    wait(COMBAT_SEEN_MS * 2);
    expect(left.nexts()).toBe(0);
  });

  it("R9952001 the board stays, and its damage lands on the loser's hero on it, by the host's own numbers", () => {
    const hits = [
      fightWhere((fight) => fight.result.winner !== fight.side && fight.parts?.left !== undefined && fight.parts.left.health > 0),
      fightWhere((fight) => fight.result.winner === fight.side && fight.parts?.left !== undefined && fight.parts.left.health > 0),
      fightWhere((fight) => (fight.parts?.left?.health ?? 1) <= 0),
    ];
    for (const watched of hits) {
      const { fight, view } = watched;
      const [side, seat] = won(watched) ? (["opponent", fight.foe.seat] as const) : (["you", view.seat] as const);
      show(watched);
      const hero = (): HTMLElement => at(testid.hero(side));
      const stat = (name: string): number => Number(hero().querySelector(name)?.textContent ?? 0);
      expect(stat(".hero-health")).toBe(view.seats[seat]?.health);
      expect(screen.queryByTestId(bgTestid.sum)).toBeNull();
      fireEvent.click(at(bgTestid.skip));
      expect(shown()).toEqual({ parts: [fight.parts?.tier, ...(fight.parts?.survivors ?? [])], damage: fight.damage });
      const left = fight.parts?.left;
      expect(stat(".hero-health")).toBe(Math.max(0, left?.health ?? 0));
      expect(stat(".hero-armor")).toBe(left?.armor);
      expect(hero().querySelector<HTMLElement>(".bg-portrait")?.dataset["state"]).toBe((left?.health ?? 0) <= 0 ? "out" : "hurt");
      expect(at(bgTestid.hit).textContent).toContain(`${String(Math.max(0, left?.health ?? 0))} Health, ${String(left?.armor)} Armor`);
      expect(document.querySelector(".bg-standings")).not.toBeNull();
      cleanup();
    }
  });

  it("R10354005 a hero knocked out below 0 has 0 Health wherever it is read, and its place still goes by the rest", () => {
    const { view, fight } = fightWhere((one) => one.parts?.left !== undefined && one.result.winner !== one.side);
    if (fight.parts === undefined) throw new Error("no parts");
    show({ view, fight: { ...fight, parts: { ...fight.parts, left: { health: -14, armor: 0 } } } });
    fireEvent.click(at(bgTestid.skip));
    expect(at(bgTestid.hit).textContent).toContain("0 Health, 0 Armor");
    const own = at(bgTestid.standing(view.seat));
    expect(own.textContent).toContain("0 Health, 0 Armor");
    expect(own.querySelector(".bg-standing__health")?.textContent).toBe("0");
    expect(document.body.textContent).not.toMatch(/[-−]14/u);
  });

  it("R9952001 the count goes up a star at a time to the damage, before it lands", () => {
    const { view, fight } = fightWhere((one) => one.damage > 5 && one.result.attacks < 6 && one.parts?.left !== undefined && one.result.winner !== one.side);
    show({ view, fight });
    const counts: number[] = [];
    for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && screen.queryByTestId(bgTestid.fight) === null; ms += 40) {
      const count = screen.queryByTestId(bgTestid.damage)?.textContent;
      if (count !== undefined && count !== null && counts.at(-1) !== Number(count)) counts.push(Number(count));
      wait(40);
    }
    expect(counts).toEqual(Array.from({ length: fight.damage + 1 }, (_, count) => count));
    expect(at(bgTestid.damage).textContent).toBe(String(fight.damage));
  });

  it("R9261000 reduced motion steps without movement", () => {
    writeSettings({ reduceMotion: true });
    show(fightWhere((fight) => fight.result.attacks > 2));
    const steps = Number(at(bgTestid.battle).dataset["steps"]);
    for (let step = 0; step < steps; step += 1) {
      expect(at(bgTestid.battle).dataset["step"]).toBe(String(step));
      expect(document.querySelector("[data-animating]")).toBeNull();
      wait(COMBAT_STILL_MS);
    }
    expect(at(bgTestid.fight)).toBeInTheDocument();
  });

  describe("R10337000 a skipped fight", () => {
    beforeAll(async () => {
      await loadSoundTables();
    });

    it.each(["alone", "with reduced motion", "by a spectator"] as const)("watched %s, it is in its log whole, and none of the rest is played", (how) => {
      writeSettings({ reduceMotion: how === "with reduced motion" });
      const watched = fightWhere((fight) => fight.result.attacks > 6);
      const { view, fight } = watched;
      const playback = playbackOf(fight);
      if (playback.kind !== "steps") throw new Error("no playback");
      const whole = playback.views.flatMap((step) => logLines(step, "en", "battlegrounds").flatMap((line) => (line === null ? [] : [line.text.full])));
      const viewer = view.seats.find(({ seat }) => seat !== view.seat && seat !== fight.foe.seat)?.seat ?? 0;
      const engine = getAudioEngine();
      const board = engine.scope();
      vi.spyOn(engine, "scope").mockReturnValue(board);
      const sounds = vi.spyOn(board, "playSfx").mockReturnValue(true);
      const attacks = (): number => sounds.mock.calls.filter(([id]) => id === "attack").length;
      show(watched, how === "by a spectator" ? spectating(watched, viewer) : {});
      const told = (): string[] => [...document.querySelectorAll(".log-line")].map((line) => line.textContent);
      const moving = (): Element[] => [...document.querySelectorAll("[data-animating]")];
      while (Number(at(bgTestid.battle).dataset["step"]) < 2) wait(TICK_MS);
      expect(told().length).toBeLessThan(whole.length);
      expect(told()).toEqual(whole.slice(0, told().length));
      const before = moving();
      const heard = attacks();
      expect(heard).toBeGreaterThan(0);
      fireEvent.click(at(bgTestid.skip));
      expect(told()).toEqual(whole);
      for (let ms = 0; ms < COMBAT_SEEN_MS; ms += TICK_MS) {
        expect(moving().filter((card) => !before.includes(card))).toEqual([]);
        wait(TICK_MS);
      }
      // The blow under way when Skip was pressed still lands; no other is struck.
      expect(attacks()).toBe(heard);
    });
  });

  it("R9261000 a mismatch shows the server's result and reports once", () => {
    const report = vi.spyOn(clientErrors, "reportClientError").mockImplementation(() => undefined);
    const watched = fightWhere((fight) => fight.parts?.left !== undefined);
    const fight = { ...watched.fight, result: { ...watched.fight.result, hash: "another" } };
    const store = show({ ...watched, fight });
    expect(screen.queryByTestId(bgTestid.battle)).toBeNull();
    expect(at(bgTestid.damage).textContent).toBe(String(fight.damage));
    act(() => {
      store.set({ fight: { ...fight } });
    });
    expect(report).toHaveBeenCalledOnce();
    const [, cause] = report.mock.calls[0] ?? [];
    expect((cause as Error).message).toBe("A Battlegrounds fight played again came to another end than the host's");

    cleanup();
    report.mockClear();
    show({ ...watched, fight: { ...fight, parts: undefined, damage: 0, unplayed: true, result: { ...fight.result, winner: "draw" } } });
    expect(within(at(bgTestid.fight)).getByRole("heading").textContent).toBe("The fight was a tie");
    expect(report).not.toHaveBeenCalled();
  });

  it("R9261000 a fight already seen, after a reload, is its result alone", () => {
    const { view, fight } = fightWhere((one) => one.parts !== undefined);
    const store = show({ view: { ...view, own: { ...view.own, ready: true } }, fight });
    expect(screen.queryByTestId(bgTestid.battle)).toBeNull();
    expect(screen.queryByTestId(bgTestid.next)).toBeNull();
    wait(COMBAT_SEEN_MS * 2);
    expect(store.nexts()).toBe(0);
  });

  it("R9253000 a Starship that launched is on the board, in its side's backrow", () => {
    const fight = fightFrom({
      seed: "ship",
      p1: { units: [1, 2, 3].map((lane) => ({ card: "battlegrounds-042", lane })) },
      p2: { units: [{ card: "core-008", lane: 1, stats: { attack: 3, health: 7 } }] },
    });
    const playback = playbackOf(fight);
    // As it launched: the board still draws the last attack, which hurts it, when the last step begins.
    const views = playback.kind === "steps" ? playback.views : [];
    const launched = views.findIndex((view) => view.you.backrow.some((card) => card !== null));
    const backrow = views[launched]?.you.backrow ?? [];
    const lane = backrow.findIndex((card) => card !== null) + 1;
    const entry = backrow[lane - 1];
    if (entry?.faceDown !== false || entry.unit === undefined) throw new Error("no Starship in the backrow");
    const { attack, health } = entry.unit;
    show({ view: everyFight()[0]?.view ?? shopView(), fight });
    for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && at(bgTestid.battle).dataset["step"] !== String(views.length - 1); ms += TICK_MS) {
      wait(TICK_MS);
    }
    const ship = at(testid.card(entry.instanceId));
    expect(ship.closest(`[data-testid="${testid.zone("you", "backrow", lane)}"]`)).not.toBeNull();
    expect(ship.querySelector(".stat-attack")?.getAttribute("data-attack")).toBe(String(attack));
    expect(ship.querySelector(".stat-health")?.getAttribute("data-health")).toBe(String(health));
  });

  it("R10022000 a fight marks a Unit's stats against its Battlegrounds card", () => {
    // Boulderfist Ogre is 4/6 here and 6/7 in 1v1 (Radiant 8/12 and 18/21); Krul 6/10 here and 1/9 there.
    const OGRE = "traininggrounds-004";
    const KRUL = "vainglorious-017";
    const numbers = {
      [OGRE]: { base: { attack: 4, health: 6 }, radiant: { attack: 8, health: 12 } },
      [KRUL]: { base: { attack: 6, health: 10 }, radiant: { attack: 12, health: 20 } },
    };
    const fight = fightFrom({
      seed: "marks",
      p1: {
        units: [
          { card: OGRE, lane: 1 },
          { card: OGRE, lane: 2, radiant: true },
          { card: OGRE, lane: 3, buffs: { attack: 1, health: 1 } },
          { card: OGRE, lane: 4, buffs: { attack: -1, health: -1 } },
          { card: KRUL, lane: 5, stats: { attack: 3, health: 10 } },
        ],
      },
      p2: { units: [{ card: "core-008", lane: 1, stats: { attack: 1, health: 9 } }] },
      numbers,
    });
    const playback = playbackOf(fight);
    if (playback.kind !== "steps") throw new Error(playback.kind);
    const units = playback.views[0]?.you.units ?? [];
    show({ view: everyFight()[0]?.view ?? shopView(), fight });
    const drawn = (lane: number) => {
      const root = at(testid.card(units[lane - 1]?.instanceId ?? ""));
      const read = (stat: string): [string | null | undefined, string | null | undefined] => {
        const found = root.querySelector(`.stat-${stat}`);
        return [found?.getAttribute(`data-${stat}`), found?.getAttribute("data-tone")];
      };
      return { attack: read("attack"), health: read("health"), glows: root.querySelector("[data-art-buffed]") !== null };
    };
    expect(drawn(1)).toEqual({ attack: ["4", "base"], health: ["6", "base"], glows: false });
    expect(drawn(2)).toEqual({ attack: ["8", "base"], health: ["12", "base"], glows: false });
    expect(drawn(3)).toEqual({ attack: ["5", "buffed"], health: ["7", "buffed"], glows: true });
    expect(drawn(4)).toEqual({ attack: ["3", "reduced"], health: ["5", "reduced"], glows: false });
    expect(drawn(5)).toEqual({ attack: ["3", "reduced"], health: ["10", "base"], glows: false });
  });

  it("R9261000 the enemy's face-down Traps are named nowhere on the page", () => {
    const names = (text: string, { fight }: Watched): boolean => {
      const theirs = fight.side === "p1" ? fight.input.p2 : fight.input.p1;
      return (theirs.backrow ?? []).some(({ card }) => text.includes(card));
    };
    // One with a backrow card its first board does not show: face down.
    const hidden = everyFight().find((one) => {
      const theirs = one.fight.side === "p1" ? one.fight.input.p2 : one.fight.input.p1;
      const playback = playbackOf(one.fight);
      return (theirs.backrow ?? []).length > 0 && playback.kind === "steps" && !names(JSON.stringify(playback.views[0]), one);
    });
    if (hidden === undefined) throw new Error("no face-down Trap in the lobby");
    show(hidden);
    expect(names(document.documentElement.outerHTML, hidden)).toBe(false);
  });
});

describe("what is not of this mode", () => {
  const VANILLA = "core-008";
  const unit = (lane: number, attack: number, health: number, card = VANILLA) => ({ card, lane, stats: { attack, health } });
  /** Each frame of the board until its last blow. */
  const played = (check: () => void): void => {
    while (screen.queryByTestId(bgTestid.battle)?.dataset["stage"] === "board") {
      check();
      wait(TICK_MS);
    }
  };

  it("R10317000 no Unit looks spent, has a way to switch position or shows a cost, and a Frozen one looks it", () => {
    const frozen = new Set<string>();
    show({
      view: everyFight()[0]?.view ?? shopView(),
      fight: fightFrom({
        seed: "frozen",
        p1: { units: [unit(1, 2, 9), unit(2, 3, 8)] },
        // Felinors vs Humans #124: it cancels an attack and Freezes the attacker.
        p2: { units: [unit(1, 3, 9)], backrow: [{ card: "felinorsvshumans-124", lane: 4 }] },
      }),
    });
    expect(document.querySelectorAll(".zone .card-unit")).toHaveLength(3);
    expect(document.querySelectorAll(".facedown-cost")).toHaveLength(0);
    played(() => {
      expect(document.querySelector(".spent-badge, [data-testid^='switch-']")).toBeNull();
      for (const card of document.querySelectorAll<HTMLElement>("[data-frozen='true']")) frozen.add(card.dataset["testid"] ?? "");
    });
    expect(frozen.size).toBeGreaterThan(0);
  });

  it("R10317001 its log has the mode's words, and says nothing of mana, prices or the graveyard", () => {
    show({
      view: everyFight()[0]?.view ?? shopView(),
      fight: fightFrom({
        seed: "words",
        p1: { units: [unit(1, 2, 5), unit(2, 3, 5)], backrow: [{ card: "felinorsvshumans-124", lane: 1 }] },
        p2: { units: [unit(1, 9, 9)], opening: [{ card: "battlegrounds-059" }] },
      }),
    });
    const said = new Set<string>();
    played(() => {
      for (const line of document.querySelectorAll(".log-line")) said.add(line.textContent);
    });
    const all = [...said].join("\n");
    expect(all).toContain("Opponent cast ");
    expect(all).toContain("was Frozen");
    expect(all).toContain("was destroyed");
    for (const word of ["mana", "graveyard", " for 0", "marked", "Cost", "in combat"]) expect(all).not.toContain(word);
  });

  it("R10317003 the standings have what the hero is left with once the damage has landed", () => {
    const { view, fight } = fightWhere((one) => (one.parts?.left?.health ?? 0) > 0 && one.damage > 0);
    show({ view, fight });
    const loser = won({ view, fight }) ? fight.foe.seat : view.seat;
    const health = (): string => at(bgTestid.standing(loser)).querySelector(".bg-standing__health")?.firstChild?.textContent ?? "";
    const before = view.seats[loser];
    expect(health()).toBe(String(before?.health));
    fireEvent.click(at(bgTestid.skip));
    expect(health()).toBe(String(fight.parts?.left?.health));
    expect(at(bgTestid.standing(loser)).textContent).toContain(`${String(fight.parts?.left?.health)} Health, ${String(fight.parts?.left?.armor)} Armor`);
  });

  it("R10317003 a win over a ghost flies no damage at it", () => {
    const { view, fight } = fightWhere((one) => one.foe.ghost && one.result.winner === one.side && one.parts !== undefined);
    if (fight.parts === undefined) throw new Error("no parts");
    show({ view, fight: { ...fight, parts: { ...fight.parts, cap: 1 } } });
    fireEvent.click(at(bgTestid.skip));
    for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && screen.queryByTestId(bgTestid.next) === null; ms += TICK_MS) {
      expect(screen.queryByTestId(bgTestid.sum)).toBeNull();
      wait(TICK_MS);
    }
    expect(at(bgTestid.fight).textContent).toContain("A ghost takes no damage.");
    expect(at(bgTestid.fight).textContent).not.toContain("At most");
  });
});

describe("the damage", () => {
  it("R9261001 the sum on screen is the fight's damage", () => {
    let capped = 0;
    let counted = 0;
    for (const watched of someFights()) {
      const { view, fight } = watched;
      const { parts, damage } = fight;
      if (parts === undefined) continue;
      counted += 1;
      show({ view: { ...view, own: { ...view.own, ready: true } }, fight });
      const text = at(bgTestid.fight).textContent;
      if (parts.left === undefined) {
        // R10317003
        expect(screen.queryByTestId(bgTestid.sum)).toBeNull();
        expect(text).not.toContain("At most");
      } else {
        expect(shown()).toEqual({ parts: [parts.tier, ...parts.survivors], damage });
        expect(text.includes("At most")).toBe(parts.cap !== undefined);
      }
      capped += parts.cap === undefined ? 0 : 1;
      if (won(watched)) expect(text).toContain(fight.foe.ghost ? "A ghost takes no damage." : `They take ${String(damage)} damage.`);
      else expect(text).toContain(`You take ${String(damage)} damage.`);
      if (parts.left === undefined) expect(screen.queryByTestId(bgTestid.hit)).toBeNull();
      else expect(at(bgTestid.hit).textContent).toContain(`${String(Math.max(0, parts.left.health))} Health, ${String(parts.left.armor)} Armor`);
      // R9951000: the one it lands on is hurt, or out where it leaves no Health.
      const face = parts.left === undefined ? undefined : parts.left.health <= 0 ? "out" : "hurt";
      expect(screen.queryByTestId(bgTestid.hit)?.querySelector<HTMLElement>(".bg-portrait")?.dataset["state"]).toBe(face);
      cleanup();
    }
    expect(capped).toBeGreaterThan(0);
    expect(counted).toBeGreaterThan(capped);
  });

  it("R9261001 every survivor in the sum has its picture and its name, a launched Starship too", () => {
    let ships = 0;
    for (const { view, fight } of someFights()) {
      if (fight.parts?.left === undefined || fight.result.winner === "draw") continue;
      show({ view: { ...view, own: { ...view.own, ready: true } }, fight });
      const survivors = [...at(bgTestid.sum).querySelectorAll("li")].slice(1);
      expect(survivors.map((survivor) => survivor.querySelector(".cf-art") !== null && survivor.querySelector(".bg-heard")?.textContent !== "")).toEqual(
        fight.parts.survivors.map(() => true),
      );
      ships += survivors.filter((survivor) => survivor.querySelector(".bg-heard")?.textContent === "Starship").length;
      cleanup();
    }
    expect(ships).toBeGreaterThan(0);
  });

  it("#10880 every tier of the sum is the shared star, told in the same order", () => {
    const { view, fight } = fightWhere((one) => one.parts?.left !== undefined && one.parts.survivors.length > 0);
    const parts = fight.parts;
    if (parts === undefined) throw new Error("no parts");
    show({ view: { ...view, own: { ...view.own, ready: true } }, fight });
    const sum = at(bgTestid.sum);
    const stars = [...sum.querySelectorAll<HTMLElement>("[data-part]")].map((part) =>
      [...part.querySelectorAll(".bg-tier-star.bg-sum__tier")].map((star) => star.textContent),
    );
    expect(stars).toEqual([parts.tier, ...parts.survivors].map((tier) => [String(tier)]));
    expect(sum.querySelector(".icon")).toBeNull();
    const told = (element: Element | null): string => (element as HTMLElement).style.getPropertyValue("--told");
    const survivors = parts.survivors.length;
    expect([...sum.querySelectorAll("li")].map(told)).toEqual(Array.from({ length: survivors + 1 }, (_, index) => String(index)));
    expect(told(sum.querySelector(".bg-sum__damage"))).toBe(String(survivors + 1));
    expect(told(at(bgTestid.hit))).toBe(String(survivors + 2));
    expect(told(at(bgTestid.fight).querySelector(".bg-between__line"))).toBe(String(survivors + 2));
  });

  it("R9261001 what the hero is left with is what the next round's view says", () => {
    const { view, fight } = fightWhere((one) => one.parts?.left !== undefined && one.result.winner !== one.side && one.round === 1);
    const left = fight.parts?.left;
    const { health, armor } = view.seats[view.seat] ?? { health: 0, armor: 0 };
    expect((left?.health ?? 0) + (left?.armor ?? 0)).toBe(health + armor - fight.damage);
  });

  it("a tie says so, and a ghost is named as one", () => {
    const { view, fight } = fightWhere((one) => one.parts !== undefined && one.result.winner === one.side);
    const ready = { ...view, own: { ...view.own, ready: true } };
    show({ view: ready, fight: { ...fight, damage: 0, parts: undefined, result: { ...fight.result, winner: "draw" } } });
    expect(within(at(bgTestid.fight)).getByRole("heading").textContent).toBe("The fight was a tie");
    expect(at(bgTestid.fight).textContent).toContain("No one takes damage.");
    expect(screen.queryByTestId(bgTestid.sum)).toBeNull();
    cleanup();

    const ghost = { ...fight, foe: { ...fight.foe, ghost: true }, parts: { tier: 1, survivors: [], ...fight.parts, left: undefined } };
    show({ view: ready, fight: ghost });
    const name = view.seats[fight.foe.seat]?.name ?? "";
    expect(at(bgTestid.fight).textContent).toContain(`Against ${name}'s ghost`);
    expect(at(bgTestid.fight).textContent).toContain("A ghost takes no damage.");
    expect(screen.queryByTestId(bgTestid.hit)).toBeNull();
    cleanup();

    show({ view, fight: ghost });
    expect(at(bgTestid.battle).textContent).toContain(`${name}'s ghost`);
  });

  it("#10557 the damage reads the same on the fight's board and where there is none, won and lost", () => {
    const cases = [
      fightWhere((one) => one.result.winner === one.side && one.parts?.left !== undefined && one.damage > 0),
      fightWhere((one) => one.result.winner !== one.side && one.result.winner !== "draw" && one.parts?.left !== undefined && one.damage > 0),
    ];
    const strongOf = (): HTMLElement => {
      const digits = at(bgTestid.damage);
      const strong = digits.parentElement;
      if (strong === null || strong.tagName !== "STRONG") throw new Error("no strong around the damage");
      return strong;
    };
    const expectDamage = (damage: number): void => {
      expect(at(bgTestid.damage).textContent).toBe(String(damage));
      const strong = strongOf();
      expect(strong.textContent).toBe(`−${String(damage)}`);
      expect(strong.querySelector('span[aria-hidden="true"]')?.textContent).toBe("−");
    };
    for (const watched of cases) {
      const { view, fight } = watched;
      // Watched to its end by the timers.
      show(watched);
      for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && screen.queryByTestId(bgTestid.fight) === null; ms += TICK_MS) wait(TICK_MS);
      expectDamage(fight.damage);
      cleanup();
      // Ended by Skip: the board stays, and the finale tells it whole.
      show(watched);
      fireEvent.click(at(bgTestid.skip));
      expect(screen.queryByTestId(bgTestid.battle)).not.toBeNull();
      expectDamage(fight.damage);
      cleanup();
      // Where there is no board: already seen, after a reload.
      show({ view: { ...view, own: { ...view.own, ready: true } }, fight });
      expect(screen.queryByTestId(bgTestid.battle)).toBeNull();
      expectDamage(fight.damage);
      cleanup();
    }
  });

  it("#10557 the count has no sign until it lands", () => {
    const { view, fight } = fightWhere((one) => one.damage > 5 && one.result.attacks < 6 && one.parts?.left !== undefined && one.result.winner !== one.side);
    show({ view, fight });
    const strongOf = (): HTMLElement | null => {
      const digits = screen.queryByTestId(bgTestid.damage)?.parentElement ?? null;
      return digits?.tagName === "STRONG" ? digits : null;
    };
    let counted = false;
    for (let ms = 0; ms < bgConstants().combatSecondsMax * 1000 && screen.queryByTestId(bgTestid.fight) === null; ms += 40) {
      const strong = strongOf();
      if (strong !== null) {
        counted = true;
        expect(strong.textContent).not.toContain("−");
      }
      wait(40);
    }
    expect(counted).toBe(true);
    expect(strongOf()?.textContent).toBe(`−${String(fight.damage)}`);
  });

  it("#10557 a tie shows no damage figure in either telling", () => {
    const wall = { units: [{ card: "core-008", lane: 1, stats: { attack: 5, health: 5 } }] };
    const tied = fightFrom({ seed: "even", p1: wall, p2: wall });
    const view = everyFight()[0]?.view ?? shopView();
    show({ view, fight: tied });
    expect(screen.queryByTestId(bgTestid.battle)).not.toBeNull();
    fireEvent.click(at(bgTestid.skip));
    expect(screen.queryByTestId(bgTestid.damage)).toBeNull();
    cleanup();

    const ready = fightWhere((one) => one.parts !== undefined && one.result.winner === one.side);
    show({
      view: { ...ready.view, own: { ...ready.view.own, ready: true } },
      fight: { ...ready.fight, damage: 0, parts: undefined, result: { ...ready.fight.result, winner: "draw" } },
    });
    expect(screen.queryByTestId(bgTestid.battle)).toBeNull();
    expect(screen.queryByTestId(bgTestid.damage)).toBeNull();
    cleanup();
  });
});
