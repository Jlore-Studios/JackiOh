// VG+ #14 J-lease's two Discovers of a crafted Field Spell's effects, against the REAL engine: each option reads
// what it does at the Cost already chosen, and at no other (R10005000). The states are real ones; only the
// options a Discover offers are swapped, so all eleven effects are drawn in both without searching seeds.

import { CATALOG } from "@jackioh/cards";
import type { Action, ActionBody } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { closeInspect } from "../cards/index.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import zhCN from "../i18n/zh-CN.json";
import { fillerDeck } from "../test/lookups.ts";
import { createGame, reduce, viewFor } from "../wasm/index.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import Prompt from "./Prompt.tsx";

type GameState = Parameters<typeof reduce>[0];

/** The fields of the state this file writes; everything else is the engine's, untouched. */
type Instance = { id: string; defId: string; zone: { z: string; player: "p1" }; [field: string]: unknown };
type Board = {
  active: "p1";
  turn: number;
  phase: string;
  players: Record<"p1" | "p2", { mana: { current: number; max: number }; hand: Instance[]; library: Instance[]; gameLog?: { playedByTag: Record<string, number>; playedCosts: number[] } }>;
  pending: { options: { key: string; label: string; selection: { pick: "mode"; option: string } }[] };
};

const J_LEASE = "vaingloriousplus-014";
const lookup = lookupFromDefs(CATALOG);

const FIELDS = ["The River", "Base Walls", "The Fountain"] as const;
const EFFECTS = [
  "Bursting Geyser",
  "Lava Stream",
  "Nesting Grounds",
  "Radiant Crystals",
  "Runic Inscriptions",
  "Shining Moonlight",
  "Snapping Plants",
  "Edge of the World",
  "Unending Stampede",
  "Treasure Trove",
  "Mysterious Portal",
] as const;
/** A Discover offers this many. */
const OFFERED = 3;

/** The engine drops an action whose nonce it has seen, so each takes its own. */
let sent = 0;

function reduced(state: GameState, body: ActionBody): GameState {
  sent += 1;
  const result = reduce(state, { ...body, playerId: "p1", nonce: `10005-${String(sent)}` } as Action);
  expect(result.error).toBeUndefined();
  return result.state;
}

function answered(state: GameState, option: string): GameState {
  const pending = viewFor(state, "p1").pending;
  if (pending?.forYou !== true) throw new Error("p1 has no prompt");
  return reduced(state, { type: "answer", choiceId: pending.choiceId, selection: [{ pick: "mode", option }] });
}

/** J-lease played with five different Costs behind it: the open prompt is the Field Spell's Cost. */
function crafting(): GameState {
  const deck = fillerDeck();
  const state = createGame({ seed: "jackioh-10005", decks: [deck, deck] });
  const layout = state as unknown as Board;
  const template = layout.players.p1.library[0];
  if (template === undefined) throw new Error("createGame dealt no library");
  const card: Instance = { ...(JSON.parse(JSON.stringify(template)) as Instance), id: "c1", defId: J_LEASE, radiant: false, zone: { z: "hand", player: "p1" } };
  delete card.knownAs;
  for (const player of ["p1", "p2"] as const) {
    layout.players[player].library = [];
    layout.players[player].hand = [];
  }
  layout.players.p1.hand.push(card);
  layout.players.p1.gameLog = { playedByTag: {}, playedCosts: [0, 1, 3, 4] };
  layout.players.p1.mana.current = 10;
  layout.players.p1.mana.max = 10;
  layout.active = "p1";
  layout.turn = 9;
  layout.phase = "main";
  return reduced(state, { type: "play", instanceId: card.id, zone: { row: "units", lane: 1 } } as ActionBody);
}

/** `state` with its open Discover offering `effects` instead. */
function offering(state: GameState, effects: readonly string[]): GameState {
  const copy = JSON.parse(JSON.stringify(state)) as GameState;
  (copy as unknown as Board).pending.options = effects.map((effect) => ({ key: `mode:${effect}`, label: effect, selection: { pick: "mode", option: effect } }));
  return copy;
}

/** Each effect of `state`'s Discover, all eleven of them: the words the view sends and the words drawn. */
function drawn(state: GameState): { effect: string; sent: string; shown: string; name: string }[] {
  const groups = Array.from({ length: Math.ceil(EFFECTS.length / OFFERED) }, (_, at) => EFFECTS.slice(at * OFFERED, (at + 1) * OFFERED));
  return groups.flatMap((effects) => {
    const view = viewFor(offering(state, effects), "p1");
    if (view.pending?.forYou !== true) throw new Error("p1 has no prompt");
    const options = view.pending.options;
    render(
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} onAction={() => undefined} />
      </CatalogContext.Provider>,
    );
    const rows = effects.map((effect) => {
      const card = screen.getByTestId(`prompt-option-mode:${effect}`);
      return {
        effect,
        sent: options.find((option) => option.key === `mode:${effect}`)?.text ?? "",
        shown: card.querySelector(".choice-card-text")?.textContent ?? "",
        name: card.querySelector(".choice-card-name")?.textContent ?? "",
      };
    });
    cleanup();
    return rows;
  });
}

/** The first and second Discover's states after choosing `field`. */
function discovers(field: string): GameState[] {
  const first = answered(crafting(), field);
  const pending = viewFor(first, "p1").pending;
  if (pending?.forYou !== true) throw new Error("p1 has no first Discover");
  const picked = pending.options[0]?.label;
  if (picked === undefined) throw new Error("the first Discover offers nothing");
  return [first, answered(first, picked)];
}

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  resetLocaleForTests();
});

describe("a crafted Field Spell's Discovers", () => {
  it("R10005000 every effect reads at the chosen Cost alone, in both Discovers", () => {
    const geyser: string[] = [];
    for (const field of FIELDS) {
      for (const state of discovers(field)) {
        const rows = drawn(state);
        expect(rows.map((row) => row.effect)).toEqual(EFFECTS);
        for (const { effect, sent, shown, name } of rows) {
          expect(name, effect).toBe(effect);
          expect(sent, `${field} ${effect}`).not.toBe("");
          expect(shown, `${field} ${effect}`).toBe(sent);
          // "1/1" is a copy's stats; any other slash would list more than one Cost's words.
          expect(shown.replace("1/1", ""), `${field} ${effect}`).not.toMatch(/[/{]/u);
        }
        geyser.push(rows[0]?.shown ?? "");
      }
    }
    expect(geyser).toEqual([2, 2, 4, 4, 6, 6].map((damage) => `Deal ${damage} damage to all enemies.`));
  });

  it("R10005000 the Chinese reader gets each Cost's own entry", async () => {
    await setLocale("zh-CN");
    const chinese: Readonly<Record<string, unknown>> = zhCN;
    for (const field of FIELDS) {
      for (const state of discovers(field)) {
        for (const { effect, sent, shown, name } of drawn(state)) {
          expect(Object.hasOwn(chinese, sent), `no zh-CN entry for ${sent}`).toBe(true);
          expect(shown, `${field} ${effect}`).toBe(chinese[sent]);
          expect(name, effect).toBe(chinese[effect]);
        }
      }
    }
  });
});
