// A store a test holds, and views for it: the shop of a lobby the real module made, changed by hand.

import type { BgAction, BgCardView, BgView } from "@jackioh/run";

import { battlegrounds } from "../../wasm/index.ts";
import type { BgStore, BgTable } from "../store.ts";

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

let uids = 1000;

export function card(id: string, changes: Partial<BgCardView> = {}): BgCardView {
  uids += 1;
  return { uid: uids, id, radiant: false, created: false, attack: 2, health: 3, keywords: [], dormant: 0, gold: 1, ...changes };
}

export type TestStore = BgStore & { acted: BgAction[]; set: (changes: Partial<BgTable>) => void; nexts: () => number };

/** A table a test changes; it writes down what is asked and answers nothing. */
export function testStore(view: BgView): TestStore {
  const listeners = new Set<() => void>();
  const acted: BgAction[] = [];
  let nexts = 0;
  let table: BgTable = { view, deadline: null, fight: null, refusal: null };
  return {
    acted,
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
