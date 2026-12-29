// The games `/dev/battlegrounds`' browser test asks for by name, each played here on the real module as that test plays it,
// to tell whether a seed deals it.

import type { BgAction, BgView } from "@jackioh/run";

import { bgConstants } from "./content.ts";
import { newDevGame } from "./devGame.ts";
import { E2E_BUYING_ROUNDS, E2E_HERO, E2E_LATE_ROUND, E2E_WATCHED_ROUND, E2E_WATCHED_STEPS, type E2eGame } from "./e2eSeed.ts";
import { playbackOf } from "./playback.ts";
import type { BgStore } from "./store.ts";

/** The seeds looked through: more, and the page would keep the browser test waiting. */
const SEEDS_TRIED = 60;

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

/** Round 1: the hero is offered, and the first Unit for sale can be bought and played and opens no find. Round 2: the power gives one. */
function openingLacks(seed: string): string | null {
  const { act, store, view } = play(`?seed=${seed}`);
  if (!view().own.heroOffer.includes(E2E_HERO)) return `${E2E_HERO} is not offered`;
  act({ type: "pickHero", id: E2E_HERO });
  const uid = view().own.shop.units[0]?.uid;
  if (uid === undefined || !act({ type: "buy", uid }) || !act({ type: "play", uid, lane: 3 })) return "the first Unit for sale cannot be bought and played";
  // Its cards would lie over the shop's buttons.
  if (view().own.finds.length > 0) return "the first Unit for sale opens a find of its own";
  act({ type: "ready", round: view().round, phase: "shop" });
  store.next();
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
    // Its cards would lie over the shop, which the browser test taps next.
    if (view().own.finds.length > 0) return `a find is open before the first tap in round ${String(round)}`;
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

const LACKS: Readonly<Record<E2eGame, (seed: string) => string | null>> = { opening: openingLacks, late: lateLacks, whole: gameLacks };

/** The first seed that deals `game`; an error with what each lacks where none does. */
export function seedFor(game: E2eGame): string {
  const lacking = new Set<string>();
  for (let index = 1; index <= SEEDS_TRIED; index += 1) {
    const seed = `bg-${String(index)}`;
    const missing = LACKS[game](seed);
    if (missing === null) return seed;
    lacking.add(missing);
  }
  throw new Error(`none of ${String(SEEDS_TRIED)} seeds deals the browser test's ${game} game: ${[...lacking].join("; ")}`);
}

const isGame = (name: string | null): name is E2eGame => name !== null && Object.hasOwn(LACKS, name);

/** The page's query, with the seed that `fits` asks for. */
export function fitted(search: string): string {
  const query = new URLSearchParams(search);
  const game = query.get("fits");
  if (isGame(game)) query.set("seed", seedFor(game));
  return query.toString();
}
