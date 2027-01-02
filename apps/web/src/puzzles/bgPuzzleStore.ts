// A Battlegrounds puzzle as the mode's screens read it (R9974000): a list of moves, drawn from the crate's answer for it
// after each. Undo takes the last off and Reset all; the crate refuses a move, and the server judges (rule 7).

import type { BgAction, BgFightView, BgPuzzle, BgPuzzleTable, BgState, BgView } from "@jackioh/run";

import type { BgStore, BgTable } from "../battlegrounds/store.ts";
import { t } from "../i18n/i18n.ts";
import { battlegrounds, carriedVersions, catalogVersion } from "../wasm/index.ts";
import { moveWords } from "./bgMoves.ts";

const SOLVER = 0;
const ENEMY = 1;

/** A known line played a move at a time; `told` is the last one in words. */
export type Playback = { line: readonly BgAction[]; played: number; told: string | null };

export type BgPuzzleBoardTable = BgTable &
  Pick<BgPuzzleTable, "enemy"> & {
    next: NonNullable<BgPuzzleTable["next"]> | null;
    log: readonly BgAction[];
    playback: Playback | null;
  };

export type BgPuzzleStore = Omit<BgStore, "table"> & {
  table: () => BgPuzzleBoardTable;
  undo: () => void;
  reset: () => void;
  /** Takes no move until `release`: an answer is with the server. */
  hold: () => void;
  release: () => void;
  /** Plays the fight of `seed` for `log`, the moves that were judged, then goes back to the table as it was and calls `seen`. */
  fightOut: (log: readonly BgAction[], seed: string, seen: () => void) => void;
  play: (line: readonly BgAction[]) => void;
  step: () => void;
};

/** Whether this build judges the puzzle as the one it was made by: the mode's content the same, the catalog one it has. */
export function carriesBgPuzzle({ version }: BgPuzzle): boolean {
  const answer = battlegrounds("puzzleVersion");
  if (answer.answer !== "puzzleVersion" || answer.version.content !== version.content) return false;
  return version.catalog === catalogVersion() || carriedVersions().includes(version.catalog);
}

/** A puzzle's seats have no names. */
function named(view: BgView): BgView {
  return { ...view, seats: view.seats.map((seat) => (seat.seat === ENEMY ? { ...seat, name: t("The enemy") } : seat)) };
}

/** The sentence alone, as the translations have it: a refused log names the move's place in it first. */
const sentence = (refusal: string): string => refusal.replace(/^action \d+: /u, "");

function fightOf(state: BgState): { view: BgView; fight: BgFightView } | null {
  const seen = battlegrounds({ view: { state, seat: SOLVER } });
  const fought = battlegrounds({ fight: { state, seat: SOLVER } });
  return seen.answer === "view" && fought.answer === "fight" && fought.fight !== null ? { view: named(seen.view), fight: fought.fight } : null;
}

export function createBgPuzzleStore(puzzle: BgPuzzle): BgPuzzleStore {
  const listeners = new Set<() => void>();
  let held = false;
  let refusals = 0;
  let seen: (() => void) | null = null;

  /** The table after `log`, or the crate's refusal of it. */
  function dealt(log: readonly BgAction[]): Pick<BgPuzzleBoardTable, "view" | "enemy" | "next" | "log"> | string {
    const answer = battlegrounds({ puzzleTable: { puzzle, log: [...log] } });
    if (answer.answer === "refused") return answer.refusal;
    if (answer.answer !== "puzzleTable") throw new Error(`puzzleTable answered ${answer.answer}`);
    const { view, enemy, next } = answer.table;
    return { view: named(view), enemy, next: next ?? null, log };
  }

  const opening = dealt([]);
  if (typeof opening === "string") throw new Error(opening);
  let table: BgPuzzleBoardTable = { ...opening, deadline: null, fight: null, refusal: null, loadouts: null, rewinds: 0, playback: null };

  function publish(next: Partial<BgPuzzleBoardTable>): void {
    table = { ...table, ...next };
    for (const listener of listeners) listener();
  }

  /** The table put back to where `log` leaves it, which nothing of is told. */
  function rewind(log: readonly BgAction[], playback: Playback | null = null): void {
    const back = dealt(log);
    if (typeof back === "string") throw new Error(back);
    publish({ ...back, fight: null, refusal: null, playback, rewinds: (table.rewinds ?? 0) + 1 });
  }

  const busy = (): boolean => held || table.fight !== null || table.playback !== null;

  return {
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    table: () => table,
    act(action) {
      if (busy()) return;
      const after = dealt([...table.log, action]);
      if (typeof after === "string") {
        refusals += 1;
        publish({ refusal: { text: sentence(after), count: refusals } });
      } else publish({ ...after, refusal: null });
    },
    undo() {
      if (!busy() && table.log.length > 0) rewind(table.log.slice(0, -1));
    },
    reset() {
      held = false;
      rewind([]);
    },
    hold() {
      held = true;
    },
    release() {
      held = false;
    },
    fightOut(log, seed, then) {
      const answer = battlegrounds({ puzzleFight: { puzzle, log: [...log], seed } });
      const fought = answer.answer === "state" ? fightOf(answer.state) : null;
      if (fought === null) {
        then();
        return;
      }
      seen = then;
      publish({ ...fought, refusal: null });
    },
    next() {
      if (table.fight === null) return;
      const then = seen;
      seen = null;
      rewind(table.log, table.playback);
      then?.();
    },
    play(line) {
      held = false;
      const playback = { line, played: 0, told: null };
      // A fight under way is seen out first: `next` then goes back to this table.
      if (table.fight === null) rewind([], playback);
      else publish({ log: [], playback });
    },
    step() {
      const { playback } = table;
      const move = playback?.line[playback.played];
      if (playback === null || move === undefined) return;
      const played = playback.played + 1;
      const told = moveWords(move, table.view);
      const after = dealt(playback.line.slice(0, played));
      if (typeof after === "string") throw new Error(after);
      publish({ ...after, playback: { ...playback, played, told } });
    },
  };
}
