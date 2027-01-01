// One Battlegrounds puzzle's turn in this browser (§18.15), as a store the shop's own screen plays on: a log of actions
// the pure crate plays again after each one, with Undo and Restart until Submit. The crate takes or refuses every move
// and judges the turn (CLAUDE.md rule 7).

import type { BgAction, BgCall, BgPuzzle, BgPuzzleVerdict, BgState, BgView } from "@jackioh/run";

import { battlegrounds } from "../wasm/index.ts";
import type { BgStore, BgTable } from "./store.ts";

/** The crate's seats: a puzzle's solver, and whom they fight. */
const SOLVER = 0;
const ENEMY = 1;

export type PuzzleTable = BgTable & {
  /** The actions taken so far. */
  moves: number;
  /** Undos and restarts so far: the shop after one is drawn anew. */
  rewinds: number;
  /** Set by Submit, after which nothing changes. */
  verdict: BgPuzzleVerdict | null;
};

export type PuzzleStore = Omit<BgStore, "table"> & {
  table: () => PuzzleTable;
  /** The enemy's seat as its own player would see it: a puzzle hides nothing of it. */
  enemy: BgView;
  undo: () => void;
  restart: () => void;
  submit: () => void;
};

/** The sentence alone: a refused log names the action's place in it first. */
const sentence = (refusal: string): string => refusal.replace(/^action \d+: /u, "");

const never = (call: BgCall, answer: string): Error => new Error(`${Object.keys(call)[0] ?? ""} answered ${answer}`);

/** `puzzle`'s shop after `log`, or the sentence that refuses it. */
function turnOf(puzzle: BgPuzzle, log: readonly BgAction[]): BgState | string {
  const call: BgCall = { puzzleTurn: { puzzle, log: [...log] } };
  const answer = battlegrounds(call);
  if (answer.answer === "state") return answer.state;
  if (answer.answer === "refused") return sentence(answer.refusal);
  throw never(call, answer.answer);
}

function viewOf(state: BgState, seat: number): BgView {
  const call: BgCall = { view: { state, seat } };
  const answer = battlegrounds(call);
  if (answer.answer !== "view") throw never(call, answer.answer);
  return answer.view;
}

/** The puzzle at its start, or why this build plays none such (R9971003). */
export function createPuzzleStore(puzzle: BgPuzzle): PuzzleStore | string {
  const start = turnOf(puzzle, []);
  if (typeof start === "string") return start;
  const listeners = new Set<() => void>();
  let log: readonly BgAction[] = [];
  let refusals = 0;
  let table: PuzzleTable = { view: viewOf(start, SOLVER), deadline: null, fight: null, refusal: null, loadouts: null, moves: 0, rewinds: 0, verdict: null };

  function publish(change: Partial<PuzzleTable>): void {
    table = { ...table, ...change };
    for (const listener of listeners) listener();
  }
  function refuse(text: string): void {
    refusals += 1;
    publish({ refusal: { text, count: refusals } });
  }
  function goTo(next: readonly BgAction[], rewinds = table.rewinds): void {
    if (table.verdict !== null) return;
    const state = turnOf(puzzle, next);
    if (typeof state === "string") {
      refuse(state);
      return;
    }
    log = next;
    publish({ view: viewOf(state, SOLVER), refusal: null, moves: log.length, rewinds });
  }

  return {
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    table: () => table,
    act: (action) => {
      goTo([...log, action]);
    },
    next: () => undefined,
    enemy: viewOf(start, ENEMY),
    undo: () => {
      goTo(log.slice(0, -1), table.rewinds + 1);
    },
    restart: () => {
      goTo([], table.rewinds + 1);
    },
    submit: () => {
      if (table.verdict !== null) return;
      const call: BgCall = { puzzleVerdict: { puzzle, log: [...log] } };
      const answer = battlegrounds(call);
      if (answer.answer === "refused") refuse(sentence(answer.refusal));
      else if (answer.answer === "puzzleVerdict") publish({ verdict: answer.verdict, refusal: null });
      else throw never(call, answer.answer);
    },
  };
}
