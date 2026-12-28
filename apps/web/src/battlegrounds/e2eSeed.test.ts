// The browser test's seed deals the games that test needs, played here on the real module as the page plays them.

import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { BgAction, BgView } from "@jackioh/run";

import { bgConstants } from "./content.ts";
import { newDevGame } from "./devGame.ts";
import { E2E_BUYING_ROUNDS, E2E_HERO, E2E_LATE_ROUND, E2E_SEED, E2E_WATCHED_ROUND, E2E_WATCHED_STEPS } from "./e2eSeed.ts";
import { playbackOf } from "./playback.ts";
import type { BgStore } from "./store.ts";

/** The seeds looked through for another one. */
const SEEDS_TRIED = 200;

const SEARCH_MS = 120_000;

/** A game, its view, and `act`, which says whether the action was taken. */
function play(search: string): { act: (action: BgAction) => boolean; store: BgStore; view: () => BgView } {
  const store = newDevGame(search, 0);
  return {
    act: (action) => {
      store.act(action);
      return store.table().refusal === null;
    },
    store,
    view: () => store.table().view,
  };
}

/** Round 1: the hero is offered, the first Unit for sale can be bought and played and opens no find, and the power then gives one. */
function openingLacks(seed: string): string | null {
  const { act, view } = play(`?seed=${seed}`);
  if (!view().own.heroOffer.includes(E2E_HERO)) return `${E2E_HERO} is not offered`;
  act({ type: "pickHero", id: E2E_HERO });
  const uid = view().own.shop.units[0]?.uid;
  if (uid === undefined || !act({ type: "buy", uid }) || !act({ type: "play", uid, lane: 3 })) return "the first Unit for sale cannot be bought and played";
  // Its cards would lie over the power's button.
  if (view().own.finds.length > 0) return "the first Unit for sale opens a find of its own";
  if (!act({ type: "heroPower", round: view().round }) || view().own.finds.length === 0) return "the power gives no find";
  return null;
}

/** The late round: the seat is alive with an augment to pick, and has a full board and a hand after the pick. */
function lateLacks(seed: string): string | null {
  const { act, view } = play(`?seed=${seed}&skip=${String(E2E_LATE_ROUND)}`);
  const place = view().seats[0]?.place ?? null;
  if (place !== null) return `the seat is out in round ${String(view().round)}, at place ${String(place)}`;
  const pick = view().own.offer?.options[0];
  if (view().round !== E2E_LATE_ROUND || pick === undefined) return `no augment is offered in round ${String(view().round)}`;
  act({ type: "pickAugment", id: pick });
  const units = view().own.board.filter(Boolean).length;
  if (units !== bgConstants().lanes) return `the board has ${String(units)} Units`;
  return view().own.hand.length === 0 ? "the hand is empty" : null;
}

/** The whole game, played as badly as the browser test does: its watched fight has Units on both sides and lasts, and the seat goes out. */
function gameLacks(seed: string): string | null {
  const { act, store, view } = play(`?seed=${seed}`);
  act({ type: "pickHero", id: view().own.heroOffer[0] ?? "" });
  while (view().phase === "shop" && (view().seats[0]?.place ?? null) === null) {
    const { round } = view();
    const augment = view().own.offer?.options[0];
    if (augment !== undefined) act({ type: "pickAugment", id: augment });
    if (round <= E2E_BUYING_ROUNDS) {
      const uid = view().own.shop.units[0]?.uid;
      if (uid === undefined || !act({ type: "buy", uid })) return `the first Unit for sale cannot be bought in round ${String(round)}`;
      // It, or the Radiant copy it completed, as the test taps the hand's last card.
      const bought = view().own.hand.at(-1);
      if (bought === undefined || !act({ type: "play", uid: bought.uid, lane: round })) return `the Unit bought cannot be played in round ${String(round)}`;
      const found = view().own.finds[0]?.options[0];
      if (found !== undefined) act({ type: "pickFind", uid: found.uid });
    }
    act({ type: "ready", round, phase: "shop" });
    if (round === E2E_WATCHED_ROUND) {
      const { fight } = store.table();
      if (fight === null || fight.input.p1.units.length === 0 || fight.input.p2.units.length === 0) return "the watched fight has an empty side";
      const playback = playbackOf(fight);
      const steps = playback.kind === "steps" ? playback.views.length : 0;
      if (steps < E2E_WATCHED_STEPS) return `the watched fight shows ${String(steps)} steps`;
    }
    store.next();
  }
  return view().seats[0]?.place === 1 ? "the seat wins" : null;
}

const lacks = (seed: string): string | null => openingLacks(seed) ?? lateLacks(seed) ?? gameLacks(seed);

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

it(
  "the browser test's seed deals its hero, a full board in the late round and a game that ends",
  () => {
    const missing = lacks(E2E_SEED);
    if (missing === null) return;
    const other = Array.from({ length: SEEDS_TRIED }, (_, index) => `bg-${String(index + 1)}`).find((seed) => lacks(seed) === null);
    expect.fail(`with E2E_SEED ${E2E_SEED}, ${missing}; put ${other ?? "a seed past those tried"} in e2eSeed.ts`);
  },
  SEARCH_MS,
);
