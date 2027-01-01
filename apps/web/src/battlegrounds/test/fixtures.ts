// A store a test holds, and views for it: the shop of a lobby the real module made, changed by hand, and the fights
// and the end of one that bots played out.

import type { BgAction, BgCall, BgCardView, BgFightView, BgState, BgView, CombatInput } from "@jackioh/run";
import type { PlayerId } from "@jackioh/shared";

import { battlegrounds } from "../../wasm/index.ts";
import type { BgWatchTurn } from "../../wire/generated/BgWatchTurn.ts";
import type { BgStore, BgTable, BgWatched } from "../store.ts";

/** Everyone's hero pick, from the module, so a field added to the view is here too. */
export function heroView(changes: Partial<BgView["own"]> = {}): BgView {
  const setup = { seed: "fixture", seats: Array.from({ length: 8 }, (_, seat) => ({ name: `Player ${String(seat + 1)}` })) };
  const created = battlegrounds({ create: { setup } });
  if (created.answer !== "state") throw new Error("no lobby");
  const seen = battlegrounds({ view: { state: created.state, seat: 0 } });
  if (seen.answer !== "view") throw new Error("no view");
  return { ...seen.view, own: { ...seen.view.own, ...changes } };
}

/** Everyone's first shop, from the module, so a field added to the view is here too. */
export function shopView(changes: Partial<BgView["own"]> = {}): BgView {
  const setup = { seed: "fixture", seats: Array.from({ length: 8 }, (_, seat) => ({ name: `Player ${String(seat + 1)}` })) };
  const created = battlegrounds({ create: { setup } });
  if (created.answer !== "state") throw new Error("no lobby");
  const ended = battlegrounds({ step: { state: created.state, entry: { salt: "fixture", step: { type: "endPhase" } } } });
  if (ended.answer !== "state") throw new Error("no shop");
  const seen = battlegrounds({ view: { state: ended.state, seat: 0 } });
  if (seen.answer !== "view") throw new Error("no view");
  return { ...seen.view, own: { ...seen.view.own, ...changes } };
}

function stateOf(call: BgCall): BgState {
  const answer = battlegrounds(call);
  if (answer.answer !== "state") throw new Error(`no lobby: ${JSON.stringify(answer).slice(0, 200)}`);
  return answer.state;
}

export type PlayedLobby = {
  /** The lobby in each round's combat. */
  combats: BgState[];
  over: BgState;
};

const played = new Map<string, PlayedLobby>();

/** Eight bots' whole game, kept for the file's other tests. The seed deals what they look for: a short ghost fight, a launched Starship that survives, a long fight. */
export function playedLobby(seed = "fixture-103"): PlayedLobby {
  const kept = played.get(seed);
  if (kept !== undefined) return kept;
  const setup = { seed, seats: Array.from({ length: 8 }, (_, seat) => ({ name: `Player ${String(seat + 1)}`, bot: 1 + (seat % 4) })) };
  const combats: BgState[] = [];
  let state = stateOf({ create: { setup } });
  let salts = 0;
  const salt = (): string => `${seed}-${String((salts += 1))}`;
  while (state.phase !== "over") {
    state = stateOf({ step: { state: stateOf({ bots: { state, salt: salt() } }), entry: { salt: salt(), step: { type: "endPhase" } } } });
    if (state.phase === "combat") combats.push(state);
  }
  const lobby = { combats, over: state };
  played.set(seed, lobby);
  return lobby;
}

export function seenBy(state: BgState, seat: number): BgView {
  const answer = battlegrounds({ view: { state, seat } });
  if (answer.answer !== "view") throw new Error("no view");
  return answer.view;
}

export function fightOf(state: BgState, seat: number): BgFightView | null {
  const answer = battlegrounds({ fight: { state, seat } });
  if (answer.answer !== "fight") throw new Error("no fight");
  return answer.fight;
}

export type Watched = { view: BgView; fight: BgFightView };

/** Every fight of a played lobby from every side of it that has a player. */
export function everyFight(): Watched[] {
  return playedLobby().combats.flatMap((state) =>
    state.seats.flatMap((_, seat) => {
      const fight = fightOf(state, seat);
      return fight === null ? [] : [{ view: seenBy(state, seat), fight }];
    }),
  );
}

/** One in so many of them, for a test that plays or draws each: an odd step, so both sides and every round are in it. */
const SAMPLED_ONE_IN = 5;

export function someFights(): Watched[] {
  return everyFight().filter((_, index) => index % SAMPLED_ONE_IN === 0);
}

/** The first of them that is `wanted`. */
export function fightWhere(wanted: (fight: BgFightView) => boolean): Watched {
  const found = everyFight().find(({ fight }) => wanted(fight));
  if (found === undefined) throw new Error("no such fight in the lobby");
  return found;
}

/** A fight between two warbands of the test's own, as a host would send it. */
export function fightFrom(input: CombatInput, side: PlayerId = "p1"): BgFightView {
  const answer = battlegrounds({ replayCombat: { input, seat: side } });
  if (answer.answer !== "replay") throw new Error("no fight");
  return { round: 1, side, foe: { seat: 1, ghost: false }, input, result: answer.replay.result, damage: 0 };
}

let uids = 1000;

export function card(id: string, changes: Partial<BgCardView> = {}): BgCardView {
  uids += 1;
  return { uid: uids, id, radiant: false, created: false, attack: 2, health: 3, keywords: [], dormant: 0, gold: 1, ...changes };
}

/** `viewer`'s table once they are out in 7th place, watching `watched`'s side of the same lobby. */
export function spectating(watched: BgWatched, viewer: number): Pick<BgTable, "view" | "watching"> {
  const out = (view: BgView): BgView => ({ ...view, seats: view.seats.map((seat) => (seat.seat === viewer ? { ...seat, health: 0, place: 7 } : seat)) });
  const view = out({ ...watched.view, seat: viewer, own: { ...watched.view.own, shop: { ...watched.view.own.shop, units: [], spell: null, backrow: null }, hand: [], board: [], backrow: [], ready: false } });
  return { view, watching: { view: out(watched.view), fight: watched.fight } };
}

export type TestStore = BgStore & { turns: BgWatchTurn[]; acted: BgAction[]; set: (changes: Partial<BgTable>) => void; nexts: () => number };

/** A table a test changes; it writes down what is asked and answers nothing. */
export function testStore(view: BgView, fight: BgFightView | null = null): TestStore {
  const listeners = new Set<() => void>();
  const acted: BgAction[] = [];
  const turns: BgWatchTurn[] = [];
  let nexts = 0;
  let table: BgTable = { view, deadline: null, fight, refusal: null, loadouts: null };
  return {
    acted,
    turns,
    watch: (turn) => {
      turns.push(turn);
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    table: () => table,
    act: (action) => {
      acted.push(action);
    },
    next: () => {
      nexts += 1;
    },
    nexts: () => nexts,
    set(changes) {
      table = { ...table, ...changes };
      for (const listener of listeners) listener();
    },
  };
}
