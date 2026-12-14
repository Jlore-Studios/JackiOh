// R7053000: the win pieces' registry (fx/wins/). The 11 cards that can win the game today each have a
// key, a shape and a planner of their own, no two alike; each piece plans inside its `gameOver` entry
// and ends within FX_MAX_TAIL_MS of it (R200) at every hold Big moments and the speed give it, draws a
// face-down card only as a card of its zone (R202), and plans nothing unheld or with the effects off.
// crates/tools/tests/acceptance.rs holds every card that can win to the manifest (rule 15).

import type { GameEvent, PlayerView } from "@jackioh/shared";
import { describe, expect, it } from "vitest";

import { ANOMALY_SET_PIECE, SET_PIECE_HOLD_CAP_MS, STARSHIP_SET_PIECE, TAKEOVER_SET_PIECE, planEntries, setPieceEntries, type AnimationEntry } from "../../game/animations.ts";
import { testid } from "../../game/contract.ts";
import { faceDownBackrow, fullBoardView } from "../../test/fixtures.ts";
import { endOf, envOf } from "../../test/signatures.ts";
import { CATALOG } from "../../wire/cards.ts";
import { FX_MAX_TAIL_MS } from "../constants.ts";
import { planFx } from "../cues.ts";
import type { FxBigMoments } from "../settings.ts";
import { SET_PIECE_KEYS } from "../setPieces.ts";
import type { FxCue } from "../types.ts";
import { WIN_CARDS, WIN_HOLD_MS, WIN_KEYS, WIN_PIECES, WIN_PLANNERS, isWinKey, planWin, winClaim, winKeyOf, winShapeOf, type WinKey } from "./index.ts";
import WIN_CARDS_JSON from "./winCards.json";

/** The issue's 11 cards (#7053), each with the ending its `gameOver` gives (Edge of the Universe both of its faces'). */
const WINNERS: readonly (readonly [string, GameEvent & { type: "gameOver" }])[] = [
  ["meditative-008", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["meditative-020", { type: "gameOver", winner: "p1", reason: "alt-win" }],
  ["stinkyscape-004", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["stinkyscape-004-4", { type: "gameOver", winner: "p2", reason: "won-by-effect" }],
  ["stinkyscape-148-1", { type: "gameOver", winner: "p1", reason: "fled" }],
  ["stinkyscape-148-1", { type: "gameOver", winner: "p1", reason: "fled-decisive" }],
  ["stinkyscapeplus-079", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["stinkyscapeplus-t-alnilam", { type: "gameOver", winner: "p2", reason: "won-by-effect" }],
  ["felinorsvshumans-082", { type: "gameOver", winner: "p2", reason: "won-by-effect" }],
  ["felinorsvshumans-196", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["stinkyscapeplusplus-039", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
  ["infiniteassault-216-1", { type: "gameOver", winner: "p1", reason: "won-by-effect" }],
];
const IDS = [...new Set(WINNERS.map(([id]) => id))];

/** The `gameOver` entry naming `id`, held as the queue holds it at these settings. */
function heldEntry(id: string, event: GameEvent & { type: "gameOver" }, view: PlayerView, bigMoments: FxBigMoments = "full", speed = 1): AnimationEntry {
  const planned = planEntries([{ ...event, wonBy: id }], view, false);
  const [entry] = setPieceEntries(planned, winClaim, { reduced: false, bigMoments, speed });
  if (entry === undefined) throw new Error("no entry");
  return entry;
}

describe("R7053000 the win pieces' registry", () => {
  it("R7053000 the 11 win cards have distinct keys and planners", () => {
    expect(IDS).toHaveLength(11);
    expect([...WIN_CARDS.keys()].sort()).toEqual([...IDS].sort());
    const keys = IDS.map((id) => winKeyOf(id));
    expect(new Set(keys).size).toBe(11);
    expect([...new Set(keys)].sort()).toEqual([...WIN_KEYS].sort());
    expect(new Set(WIN_KEYS.map((key) => WIN_PIECES[key].shape)).size).toBe(WIN_KEYS.length);
    expect(new Set(WIN_KEYS.map((key) => WIN_PLANNERS[key])).size).toBe(WIN_KEYS.length);
    // No win key is a set piece's or another moment's, so no board reads one as the other.
    for (const key of WIN_KEYS) {
      expect((SET_PIECE_KEYS as readonly string[]).includes(key), key).toBe(false);
      expect([TAKEOVER_SET_PIECE, STARSHIP_SET_PIECE, ANOMALY_SET_PIECE].includes(key), key).toBe(false);
      expect(winShapeOf(key)).toBe(WIN_PIECES[key].shape);
    }
  });

  it("R7053000 every manifest id is a catalog card with a spec and planner", () => {
    const manifest = WIN_CARDS_JSON as Readonly<Record<string, string>>;
    for (const [id, key] of Object.entries(manifest)) {
      expect(CATALOG[id], id).toBeDefined();
      expect(isWinKey(key), `${id}: ${key}`).toBe(true);
      if (!isWinKey(key)) continue;
      expect(WIN_PIECES[key], key).toBeDefined();
      expect(typeof WIN_PLANNERS[key], key).toBe("function");
    }
    expect(WIN_CARDS.size).toBe(Object.keys(manifest).length);
    // R97's sentinel never names a piece.
    expect(winKeyOf("hidden")).toBeUndefined();
    expect(winKeyOf(undefined)).toBeUndefined();
  });

  it.each(WINNERS)("R7053000 each piece ends within FX_MAX_TAIL_MS and draws a face-down card as a back: %s", (id, event) => {
    const key = winKeyOf(id) as WinKey;
    // A board with a face-down card on each side: it may be drawn only as its zone, never as a card.
    const base = fullBoardView();
    const view: PlayerView = {
      ...base,
      you: { ...base.you, backrow: [faceDownBackrow, ...base.you.backrow.slice(1)] },
      opponent: { ...base.opponent, backrow: [faceDownBackrow, ...base.opponent.backrow.slice(1)] },
    };
    for (const bigMoments of ["full", "short"] as const) {
      for (const speed of [0.25, 1, 3]) {
        const entry = heldEntry(id, event, view, bigMoments, speed);
        expect(entry.setPiece?.key).toBe(key);
        const plan = planWin(entry, view, envOf());
        expect(plan, `${id} ${bigMoments} ${String(speed)}`).not.toBeNull();
        const cues: readonly FxCue[] = plan?.cues ?? [];
        expect(cues.some((cue) => cue.kind === "setPiece" && cue.shape === WIN_PIECES[key].shape)).toBe(true);
        for (const cue of cues) {
          expect(cue.delayMs, `${id} ${cue.kind}`).toBeGreaterThanOrEqual(0);
          expect(cue.delayMs, `${id} ${cue.kind}`).toBeLessThanOrEqual(entry.durationMs);
          expect(endOf(cue), `${id} ${cue.kind}`).toBeLessThanOrEqual(entry.durationMs + FX_MAX_TAIL_MS);
        }
        // It draws the gameOver in place of its own row, and names no card.
        expect(plan?.replaces.has(entry.events[0] as GameEvent)).toBe(true);
        const text = JSON.stringify(cues);
        expect(text).not.toContain(id);
        // The only cards it anchors on are those the board shows face up; a face-down one is its zone.
        const shown = new Set([...view.you.units, ...view.opponent.units, ...view.you.backrow, ...view.opponent.backrow].flatMap((card) => (card !== null && "instanceId" in card ? [testid.card(card.instanceId)] : [])));
        for (const match of text.matchAll(/"testid":"(card-[^"]+)"/g)) expect(shown.has(match[1] ?? ""), match[1]).toBe(true);
      }
    }
  });

  it("R7053000 an unheld entry or the effects off plans no piece, and planFx draws it", () => {
    const view = fullBoardView();
    const [id, event] = WINNERS[0] ?? ["", { type: "gameOver", winner: "p1", reason: "won-by-effect" }];
    const held = heldEntry(id, event, view);
    expect(planWin(held, view, envOf({ intensity: 0 }))).toBeNull();
    const { setPiece: _, ...unheld } = held;
    expect(planWin({ ...unheld, durationMs: 0 }, view, envOf())).toBeNull();
    // Another key's hold is not this card's piece.
    expect(planWin({ ...held, setPiece: { key: "edgeTear", holdMs: 1_000 } }, view, envOf())).toBeNull();
    // planFx composes it beside every other planner.
    const cues = planFx(held, view, envOf());
    expect(cues.some((cue) => cue.kind === "setPiece" && cue.shape === "summit")).toBe(true);
    // Big moments off holds nothing, so nothing plans.
    expect(heldEntry(id, event, view, "off").setPiece).toBeUndefined();
  });

  it("R7053000 each win piece asks for a beat under the cap", () => {
    for (const key of WIN_KEYS) {
      expect(WIN_HOLD_MS[key]).toBeGreaterThan(0);
      expect(WIN_HOLD_MS[key]).toBeLessThanOrEqual(SET_PIECE_HOLD_CAP_MS);
    }
  });
});
