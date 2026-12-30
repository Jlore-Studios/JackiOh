// The bartender at work, over whole games a player plays out on the real module.

import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgCardView, BgView } from "@jackioh/run";

import { setAudioEngineForTests } from "../../audio/engine.ts";
import { createVoiceFloor, type VoiceFloor } from "../../audio/voiceFloor.ts";
import { createRng } from "../../fx/rng.ts";
import { bgConstants, bgContent } from "../content.ts";
import { createLocalGame } from "../local.ts";
import { shopEvents, type ShopEvent } from "../shop/events.ts";
import { FLOOR } from "../sound/config.ts";
import { card, shopView } from "../test/fixtures.ts";
import { playOut } from "../test/patron.ts";
import { talkingEngine, type Talking } from "../test/talking.ts";
import { loadBook, type Book, type Words } from "./book.ts";
import { MANY_REFRESHES } from "./config.ts";
import { createKeeper, type Keeper } from "./keeper.ts";
import { bartenderQuiet } from "./quiet.ts";
import { BARTENDERS, type BartenderId } from "./who.ts";

const books = new Map<BartenderId, Book>();
beforeAll(async () => {
  for (const who of BARTENDERS) books.set(who, await loadBook(who));
});

let talking: Talking;
let floor: VoiceFloor;

beforeEach(() => {
  vi.useFakeTimers();
  talking = talkingEngine();
  setAudioEngineForTests(talking.engine);
  floor = createVoiceFloor(talking.engine);
});

afterEach(() => {
  bartenderQuiet.write(false);
  setAudioEngineForTests(null);
  vi.useRealTimers();
});

const bookOf = (who: BartenderId): Book => {
  const book = books.get(who);
  if (book === undefined) throw new Error(who);
  return book;
};

/** A keeper with `who`'s lines, and everything its bubble said. */
function keeping(who: BartenderId, seed: number): { keeper: Keeper; shown: Words[] } {
  const keeper = createKeeper(floor, seed);
  const shown: Words[] = [];
  keeper.subscribe(() => {
    const words = keeper.saying();
    if (words !== null) shown.push(words);
  });
  keeper.begin(bookOf(who));
  return { keeper, shown };
}

const wait = (ms: number): void => {
  vi.advanceTimersByTime(ms);
};
const shop = (own: Partial<BgView["own"]> = {}, round = 2): BgView => ({ ...shopView(own), round });
const cardLine = (): void => {
  const out = talking.engine.scope();
  floor.ask({ priority: FLOOR.card, waitMs: 600, speak: () => out.playVoice("battlegrounds-001", "play", 0, FLOOR.card) });
};
const linesOf = (who: BartenderId, moment: string): Words[] => (bookOf(who).pools.get(moment) ?? []).map(({ words }) => words);

type Game = { shown: Words[]; rounds: number };

/** One game played out by someone who acts every few seconds, whose cards say their lines as often as the mode's do. */
async function game(who: BartenderId, seed: number): Promise<Game> {
  const roll = createRng(seed);
  let salts = 0;
  const store = createLocalGame({ seed: `bar ${String(seed)}`, salt: () => `s${String((salts += 1))}`, names: Array.from({ length: 8 }, (_, at) => `Player ${String(at + 1)}`) });
  const { keeper, shown } = keeping(who, seed);
  let last: BgView | null = null;
  const look = (): void => {
    const { view } = store.table();
    if (view === last) return;
    for (const event of view.phase === "shop" ? shopEvents(last, view) : []) {
      if (event.type === "play" && roll() < 1 / 3) cardLine();
      keeper.hear(event, view);
    }
    keeper.see(view);
    last = view;
  };
  const end = await playOut(
    store,
    roll,
    () => {
      look();
      wait(1200 + Math.floor(roll() * 3500));
      return Promise.resolve();
    },
    () => {
      look();
      wait(9000);
      return Promise.resolve();
    },
  );
  return { shown, rounds: end.round };
}

describe("R9954001 what the bartender says", () => {
  it("R9954001 a whole game: something in most rounds, and never one line twice, nor over anyone", async () => {
    for (const [at, who] of BARTENDERS.entries()) {
      const { shown, rounds } = await game(who, at + 1);
      const said = shown.map(([english]) => english);
      expect(new Set(said).size, said.join(" / ")).toBe(said.length);
      expect(said.length).toBeGreaterThanOrEqual(rounds);
      expect(linesOf(who, "open")).toContain(shown[0]);
      const farewells = ["first", "placed", "out"].flatMap((moment) => linesOf(who, moment));
      expect(farewells).toContain(shown.at(-1));
      expect(talking.overlaps).toEqual([]);
    }
  }, 60_000);

  it("R9954001 the card's line comes first, and the bartender after it", () => {
    const { keeper } = keeping("bobby", 3);
    cardLine();
    keeper.hear({ type: "open", round: 1 }, shop({}, 1));
    wait(10_000);
    expect(talking.heard.map(({ priority }) => priority)).toEqual([FLOOR.card, FLOOR.bartender]);
    const [first, second] = talking.heard;
    expect(second?.at).toBeGreaterThanOrEqual(first?.ends ?? Infinity);
    expect(talking.overlaps).toEqual([]);
  });

  it("R9954001 a card cuts in on them, and their bubble says the rest", () => {
    const { keeper } = keeping("bobby", 3);
    keeper.hear({ type: "open", round: 1 }, shop({}, 1));
    wait(400);
    cardLine();
    wait(100);
    expect(talking.heard.at(-1)?.priority).toBe(FLOOR.card);
    expect(keeper.saying()).not.toBeNull();
    wait(8000);
    expect(keeper.saying()).toBeNull();
  });

  it("R9954001 cards played one on another get no word", () => {
    const { keeper, shown } = keeping("bobby", 5);
    const [unit = ""] = Object.keys(bgContent().units);
    for (let played = 0; played < 40; played += 1) {
      keeper.hear({ type: "play", card: card(unit), uid: 1 }, shop());
      wait(700);
    }
    wait(5000);
    // The first of them is not yet one of a run.
    expect(shown.length).toBeLessThanOrEqual(1);
  });

  it("R9954001 each moment has its own words", () => {
    const [trap] = Object.values(bgContent().backrow).filter((one) => one?.kind === "trap" && !bookOf("bobby").pools.has(`card:${one.id}`));
    if (trap === undefined) throw new Error("no trap");
    const three = [card(trap.id), card(trap.id), card(trap.id), null, null];
    const { id: _hidden, ...unseen } = card(trap.id);
    const base = shop();
    const mine = base.seats[base.seat];
    if (mine === undefined) throw new Error("no seat");
    const seated = (changes: Partial<typeof mine>, others: number | null = null): BgView => ({
      ...base,
      seats: base.seats.map((seat, at) => (at === base.seat ? { ...seat, ...changes } : { ...seat, place: at > 1 ? others : null })),
    });
    const fought = (outcome: "won" | "lost" | "tied"): (typeof mine)["results"] => [{ round: 1, foe: { seat: 1, ghost: false }, outcome, damage: 0 }];
    const told: [moment: string, event: ShopEvent, view: BgView][] = [
      ["open", { type: "open", round: 1 }, shop({}, 1)],
      ["two", { type: "open", round: 2 }, seated({}, 5)],
      ["low", { type: "open", round: 2 }, seated({ health: 5, armor: 0 })],
      ["won", { type: "open", round: 2 }, seated({ results: fought("won"), streak: 1 })],
      ["lost", { type: "open", round: 2 }, seated({ results: fought("lost"), streak: -1 })],
      ["tied", { type: "open", round: 2 }, seated({ results: fought("tied"), streak: 0 })],
      ["streak", { type: "open", round: 2 }, seated({ results: fought("won"), streak: 3 })],
      ["skid", { type: "open", round: 2 }, seated({ results: fought("lost"), streak: -3 })],
      ["tier", { type: "tierUp", tier: 3 }, base],
      ["top", { type: "tierUp", tier: bgConstants().tierMax }, base],
      ["triple", { type: "triple", card: card(trap.id, { radiant: true }) }, base],
      ["trap", { type: "play", card: card(trap.id), uid: 1 }, shop({ backrow: [card(trap.id), null, null, null, null] })],
      // Of a Trap armed unseen they say no more than of any other.
      ["trap", { type: "play", card: unseen, uid: 1 }, shop({ backrow: [unseen as BgCardView, null, null, null, null] })],
      ["three", { type: "play", card: card(trap.id), uid: 1 }, shop({ backrow: three })],
    ];
    for (const [moment, event, view] of told) {
      const heard = new Set<Words>();
      for (let seed = 1; seed <= 12; seed += 1) {
        const { keeper, shown } = keeping("bobby", seed);
        keeper.hear(event, view);
        wait(6000);
        for (const words of shown) heard.add(words);
        keeper.hush();
      }
      expect(heard.size, moment).toBeGreaterThan(0);
      const fits = [...linesOf("bobby", moment), ...linesOf("bobby", "chat")];
      for (const words of heard) expect(fits, `${moment}: ${words[0]}`).toContain(words);
    }
  });

  it("R9954001 the refresh that makes many gets a word, and no other", () => {
    let spoken = 0;
    for (let seed = 1; seed <= 12; seed += 1) {
      const { keeper, shown } = keeping("bobby", seed);
      keeper.hear({ type: "open", round: 2 }, shop());
      wait(12_000);
      const before = shown.length;
      for (let refresh = 1; refresh <= MANY_REFRESHES * 2; refresh += 1) {
        keeper.hear({ type: "refresh" }, shop());
        wait(12_000);
        expect(shown.length - before).toBeLessThanOrEqual(refresh < MANY_REFRESHES ? 0 : 1);
      }
      spoken += shown.length - before;
      keeper.hush();
    }
    expect(spoken).toBeGreaterThan(3);
  });

  it("R9954001 leaving the shop ends what they were saying, and a page opened on a game that is over hears no farewell", () => {
    const { keeper } = keeping("bobby", 3);
    keeper.hear({ type: "open", round: 1 }, shop({}, 1));
    keeper.see(shop({}, 1));
    wait(300);
    expect(talking.engine.speaking()).toBe(true);
    keeper.see({ ...shop({}, 1), phase: "combat" });
    expect(talking.engine.speaking()).toBe(false);
    expect(keeper.saying()).toBeNull();
    const late = keeping("bobby", 3);
    const base = shop();
    late.keeper.see({ ...base, phase: "over", seats: base.seats.map((seat, at) => ({ ...seat, place: at + 1 })) });
    wait(3000);
    expect(late.shown).toEqual([]);
  });
});

describe("R9954001 the farewell", () => {
  it("R9954001 is said once as the viewer's place is known, and stays", () => {
    for (const [place, moment] of [[1, "first"], [3, "placed"], [6, "out"]] as const) {
      const { keeper, shown } = keeping("bobby", place);
      const base = shop();
      const placed = (at: number): BgView => ({ ...base, seats: base.seats.map((seat) => (seat.seat === base.seat ? { ...seat, place: at } : seat)) });
      keeper.see(base);
      keeper.see(placed(place));
      wait(60_000);
      keeper.see({ ...placed(place), phase: "over" });
      wait(5000);
      expect(shown).toHaveLength(1);
      expect(linesOf("bobby", moment)).toContain(keeper.saying());
      keeper.hush();
    }
  });

  it("R9954001 waits for the end while the viewer watches the others, though it had begun", () => {
    const base = shop();
    const out: BgView = { ...base, seats: base.seats.map((seat) => (seat.seat === base.seat ? { ...seat, place: 6 } : seat)) };
    for (const begun of [0, 300]) {
      const { keeper, shown } = keeping("bobby", 6);
      keeper.see(base);
      // The server sends the viewer's own view first.
      keeper.see(out);
      wait(begun);
      keeper.see(out, true);
      expect(keeper.saying()).toBeNull();
      expect(talking.engine.speaking()).toBe(false);
      const before = [talking.heard.length, shown.length];
      for (const phase of ["combat", "shop"] as const) {
        keeper.see({ ...out, phase }, true);
        wait(30_000);
      }
      expect([talking.heard.length, shown.length]).toEqual(before);
      keeper.see({ ...out, phase: "over" });
      wait(5000);
      expect(linesOf("bobby", "out")).toContain(keeper.saying());
      expect(new Set(shown).size).toBe(shown.length);
      keeper.hush();
    }
  });
});

describe("R9954002 quieting the bartender", () => {
  it("R9954002 takes their voice and their bubble at once, and leaves the cards theirs", () => {
    const { keeper, shown } = keeping("bobby", 3);
    bartenderQuiet.write(true);
    keeper.hear({ type: "open", round: 1 }, shop({}, 1));
    keeper.hear({ type: "tierUp", tier: 2 }, shop());
    cardLine();
    wait(8000);
    expect(shown).toEqual([]);
    expect(talking.heard.map(({ priority }) => priority)).toEqual([FLOOR.card]);
    bartenderQuiet.write(false);
    keeper.hear({ type: "triple", card: card("bg-tubbs", { radiant: true }) }, shop());
    wait(8000);
    expect(shown).toHaveLength(1);
  });

  it("R9954002 with the sound off they say it in the bubble alone", () => {
    talking.muted = true;
    const { keeper, shown } = keeping("bobby", 3);
    keeper.hear({ type: "open", round: 1 }, shop({}, 1));
    wait(300);
    expect(shown).toHaveLength(1);
    expect(talking.heard).toEqual([]);
  });
});
