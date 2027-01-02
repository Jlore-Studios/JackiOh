// A whole game of Battlegrounds in this browser: one person against bots, with no server. It is the lobby's host, so
// it alone holds the `BgState` (every hand, shop and Trap), keeps the clock and salts the steps; the rules are the
// pure crate's, reached through the engine module (CLAUDE.md rules 4 and 7).

import type { BgAction, BgCall, BgEntry, BgFightView, BgState, BgStep, BgView } from "@jackioh/run";

import type { SeatLoadout } from "../cards/loadouts.ts";
import { defaultMonotonic } from "../game/net.ts";
import { battlegrounds } from "../wasm/index.ts";
import { LOCAL_BOT_STRENGTHS, WATCH_ROUND_MS } from "./config.ts";
import { bgConstants } from "./content.ts";
import type { BgStore, BgTable } from "./store.ts";

/** The person's seat. */
const SEAT = 0;

export type LocalGameOptions = {
  seed: string;
  /** A new secret for each step (`BgEntry.salt`). */
  salt: () => string;
  /** The person's name, then each bot's. */
  names: readonly string[];
  /** Start at this round's shop, bots having played the person's seat up to it. */
  skip?: number;
  /** What each seat wears (R9962000); the defaults when absent. */
  loadouts?: readonly SeatLoadout[] | null;
  /** Each phase waits for the person, its clock shown all the same: for a test that measures a screen for longer. */
  waits?: boolean;
  /** Ticks the phase clock from this source, so a wall-clock step moves neither readout nor end. */
  monotonic?: () => number;
};

function stateOf(call: BgCall): BgState {
  const answer = battlegrounds(call);
  if (answer.answer === "state") return answer.state;
  throw new Error(answer.answer === "refused" ? answer.refusal : `${JSON.stringify(call).slice(0, 20)} answered ${answer.answer}`);
}

function viewOf(state: BgState): BgView {
  const answer = battlegrounds({ view: { state, seat: SEAT } });
  if (answer.answer !== "view") throw new Error(`view answered ${answer.answer}`);
  return answer.view;
}

function fightOf(state: BgState): BgFightView | null {
  const answer = battlegrounds({ fight: { state, seat: SEAT } });
  return answer.answer === "fight" ? answer.fight : null;
}

function allReady(state: BgState): boolean {
  const answer = battlegrounds({ allReady: { state } });
  return answer.answer === "allReady" && answer.ready;
}

export function createLocalGame({ seed, salt, names, skip, loadouts = null, waits = false, monotonic = defaultMonotonic }: LocalGameOptions): BgStore {
  const listeners = new Set<() => void>();
  let timer: ReturnType<typeof setTimeout> | null = null;
  let deadline: number | null = null;
  let refusals = 0;

  const step = (from: BgState, taken: BgStep): BgState => stateOf({ step: { state: from, entry: { salt: salt(), step: taken } } });
  const bots = (from: BgState): BgState => stateOf({ bots: { state: from, salt: salt() } });
  const isOut = (of: BgState): boolean => of.phase === "over" || (of.seats[SEAT]?.place ?? null) !== null;

  /** The bots' turn, and the end of each phase everyone is done with, up to what the person has to do. */
  function settle(from: BgState): BgState {
    let at = from;
    while (!isOut(at) && at.phase !== "combat") {
      at = bots(at);
      if (!allReady(at)) break;
      at = step(at, { type: "endPhase" });
    }
    return at;
  }

  function skipTo(round: number, from: BgState): BgState {
    let at = step(from, { type: "seat", seat: SEAT, bot: bgConstants().botStrengths });
    while (!isOut(at) && at.round < round) at = step(bots(at), { type: "endPhase" });
    return step(at, { type: "seat", seat: SEAT });
  }

  const seats = names.map((name, index) =>
    index === SEAT ? { name } : { name, bot: LOCAL_BOT_STRENGTHS[(index - 1) % LOCAL_BOT_STRENGTHS.length] ?? LOCAL_BOT_STRENGTHS[0] },
  );
  let state = stateOf({ create: { setup: { seed, seats } } });
  if (skip !== undefined && skip > 0) state = skipTo(skip, state);
  state = settle(state);

  /** The bots' next shop and its combat, once the person is out. */
  function playRound(from: BgState): BgState {
    let at = from;
    do at = step(bots(at), { type: "endPhase" });
    while (at.phase === "combat");
    return at;
  }

  /** While a screen is there to see it: runs the phase's clock out, and plays on to the last place without the person. */
  function arm(): void {
    if (timer !== null) clearTimeout(timer);
    timer = null;
    if (listeners.size === 0) return;
    if (isOut(state)) {
      if (state.phase !== "over") timer = setTimeout(() => publish(playRound(state)), WATCH_ROUND_MS);
    } else if (deadline !== null && !waits) timer = setTimeout(endPhase, Math.max(0, deadline - monotonic()));
  }

  /** Starts the clock of the phase the state is in, anchored to the monotonic clock. */
  function startClock(view: BgView): void {
    deadline = view.seconds <= 0 || isOut(state) ? null : monotonic() + view.seconds * 1000;
    arm();
  }

  function tableOf(view: BgView): BgTable {
    return { view, deadline, fight: view.phase === "combat" ? fightOf(state) : null, refusal: null, loadouts };
  }

  const first = viewOf(state);
  startClock(first);
  let table = tableOf(first);

  function publish(next: BgState): void {
    const moved = next.phase !== state.phase || next.round !== state.round || isOut(next) !== isOut(state);
    state = next;
    const view = viewOf(state);
    if (moved) startClock(view);
    table = tableOf(view);
    for (const listener of listeners) listener();
  }

  function endPhase(): void {
    publish(settle(step(state, { type: "endPhase" })));
  }

  return {
    subscribe(listener) {
      listeners.add(listener);
      if (listeners.size === 1) arm();
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) arm();
      };
    },
    table: () => table,
    act(action: BgAction) {
      const entry: BgEntry = { salt: salt(), step: { type: "act", seat: SEAT, action } };
      const answer = battlegrounds({ step: { state, entry } });
      if (answer.answer === "state") {
        publish(settle(answer.state));
        return;
      }
      if (answer.answer !== "refused") throw new Error(`step answered ${answer.answer}`);
      refusals += 1;
      table = { ...table, refusal: { text: answer.refusal, count: refusals } };
      for (const listener of listeners) listener();
    },
    next() {
      if (state.phase === "combat" && !isOut(state)) endPhase();
    },
  };
}
