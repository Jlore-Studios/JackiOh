// Spec 36's driver (#552, MN09): a hotseat game played by `window.__jackioh` alone, one step at a time,
// so every card of a set can be played once through the browser without a line of card knowledge.
// A step reads the raw state only for whose move it is (as the AI's `seat_to_act` does), the rest from
// the seat's `viewFor` and `legalActions` (R211); `reduce` still refuses anything illegal (SPEC §9.3).

import type { ActionBody, JackiOhDevHandle, PlayerId } from "./types.ts";
import { PROMPT_CARD_OPTION_LIMIT, UNIT_ZONES } from "../../apps/web/src/wire/engineConfig.ts";
import { isDeckableDef } from "./deckable.ts";
import { CARD_VALUE } from "./testids.ts";

/** What one step did. A hand-over only moves the device, so the next step reads a board drawn for that seat. */
export type PlayStep =
  | { kind: "handOver"; seat: PlayerId }
  | { kind: "mulligan"; seat: PlayerId }
  /** `drawn`: the `data-prompt-kind` the board draws the view's prompt with (`boardKind`); `shown`: the one it drew. */
  | { kind: "answer"; seat: PlayerId; prompt: string; promptKind: string; drawn: string; shown: string | null; error: string | null }
  | { kind: "play"; seat: PlayerId; defId: string; instanceId: string; error: string | null }
  /** `held`: the cards still to play in the seat's hand; `deck`: the cards left in its deck. */
  | { kind: "end"; seat: PlayerId; turn: number; held: string[]; deck: number }
  | { kind: "over"; why: string };

/** The parts of `viewFor` the driver reads (a structural subset of `PlayerView`). */
type ViewLike = {
  pending?: { forYou?: boolean; kind?: string; prompt?: string; options?: unknown[]; max?: number } | null;
  you: { hand: { instanceId: string; defId: string }[] | { count: number }; libraryCount?: number };
};

type StateLike = {
  active: PlayerId;
  turn: number;
  result: unknown;
  pending: { playerId?: PlayerId } | null;
  mulligan?: Record<PlayerId, { keep: string[] | null } | undefined>;
};

type Handle = Required<Pick<JackiOhDevHandle, "view" | "legal" | "setSeat">> & JackiOhDevHandle;

export function seatToAct(state: StateLike): PlayerId {
  if (state.mulligan !== undefined) {
    const owing = (["p1", "p2"] as const).find((seat) => state.mulligan?.[seat]?.keep === null);
    if (owing !== undefined) return owing;
  }
  return state.pending?.playerId ?? state.active;
}

function dispatched(handle: Handle, body: ActionBody, seat: PlayerId): string | null {
  const result = handle.dispatch({ ...body, playerId: seat }) as unknown as { error?: string } | undefined;
  return result?.error ?? null;
}

/** The one `over` a game may end on: a card won it (the heroes cannot die, so only a Wincon ends one). */
export const GAME_OVER = "the game is over";

/**
 * The engine's `PROMPT_CARD_OPTION_LIMIT` (`contract.ts` reads it as `DISCOVER_OPTION_LIMIT`): a "Choose one"
 * this short is drawn as a Discover pop-up. #2757: a Choose one of one lane is no Discover but its lanes on
 * the board, a `mode` all the same: every option is `mode:lane-<n>`, n of the engine's `UNIT_ZONES` lanes.
 */
const LANE_KEY = /^mode:lane-([1-9]\d*)$/;

function optionKey(option: unknown): string {
  const key = typeof option === "object" && option !== null ? (option as { key?: unknown }).key : undefined;
  return typeof key === "string" ? key : "";
}

function isLanePick(pending: { options?: unknown[]; max?: number }): boolean {
  const options = pending.options ?? [];
  const inBoard = (option: unknown): boolean => Number(LANE_KEY.exec(optionKey(option))?.[1] ?? 0) <= UNIT_ZONES && LANE_KEY.test(optionKey(option));
  return (pending.max ?? 1) <= 1 && options.length > 0 && options.every(inBoard);
}

/** The `data-prompt-kind` the board draws a prompt with (`apps/web/src/game/Prompt.tsx`, the M5-T4 contract). */
export function boardKind(pending: { kind?: string; options?: unknown[]; max?: number }): string {
  const kind = pending.kind ?? "";
  return kind === "mode" && (pending.options?.length ?? 0) <= PROMPT_CARD_OPTION_LIMIT && !isLanePick(pending) ? "discover" : kind;
}

/**
 * The prompt kind (`boardKind`) the next step will answer, if the seat owing the move holds the device
 * and a prompt. The spec waits on the board to draw it first: it swaps its view only after the animations.
 */
export function owedPromptKind(handle: Handle): string | null {
  const state = handle.state as unknown as StateLike;
  if (state.result !== null && state.result !== undefined) return null;
  const seat = seatToAct(state);
  if (handle.seat !== seat) return null;
  if (state.mulligan !== undefined && state.mulligan[seat]?.keep === null) return null;
  const view = handle.view() as unknown as ViewLike;
  return view.pending?.forYou === true ? boardKind(view.pending) : null;
}

/** One step (see the header). `doc` gives the open prompt's `data-prompt-kind`, so the spec can check the board showed the view's prompt. */
export function playStep(handle: Handle, toPlay: ReadonlySet<string>, doc: Document): PlayStep {
  const state = handle.state as unknown as StateLike;
  if (state.result !== null && state.result !== undefined) return { kind: "over", why: GAME_OVER };
  const seat = seatToAct(state);
  if (handle.seat !== seat) {
    handle.setSeat(seat);
    return { kind: "handOver", seat };
  }
  const view = handle.view() as unknown as ViewLike;
  const legal = handle.legal();

  if (state.mulligan !== undefined && state.mulligan[seat]?.keep === null) {
    const keepAll = legal
      .filter((body): body is Extract<ActionBody, { type: "mulligan" }> => body.type === "mulligan")
      .sort((a, b) => b.keep.length - a.keep.length)[0];
    if (keepAll === undefined) return { kind: "over", why: `${seat} owes a mulligan and has no answer` };
    dispatched(handle, keepAll, seat);
    return { kind: "mulligan", seat };
  }

  if (view.pending?.forYou === true) {
    const answer = legal.find((body) => body.type === "answer");
    if (answer === undefined) return { kind: "over", why: `${seat}'s ${view.pending.kind ?? "?"} prompt lists no answer` };
    const shown = doc.querySelector('[data-testid="prompt-modal"]')?.getAttribute("data-prompt-kind") ?? null;
    const error = dispatched(handle, answer, seat);
    return { kind: "answer", seat, prompt: view.pending.prompt ?? "", promptKind: view.pending.kind ?? "", drawn: boardKind(view.pending), shown, error };
  }

  const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
  for (const card of hand) {
    if (!toPlay.has(card.defId)) continue;
    const play = legal.find((body) => body.type === "play" && body.instanceId === card.instanceId);
    if (play === undefined) continue;
    const error = dispatched(handle, play, seat);
    return { kind: "play", seat, defId: card.defId, instanceId: card.instanceId, error };
  }

  const end = legal.find((body) => body.type === "endTurn");
  if (end === undefined) return { kind: "over", why: `${seat} can neither play nor end the turn` };
  const held = hand.filter((card) => toPlay.has(card.defId)).map((card) => card.defId);
  dispatched(handle, end, seat);
  return { kind: "end", seat, turn: state.turn, held, deck: view.you.libraryCount ?? 0 };
}

/* the decks */

/** The fields of a catalog entry (`crates/cards/catalog.json`) the decks are built from. */
export type CatalogRow = {
  id: string;
  name: string;
  set: string;
  type: string;
  token?: boolean;
  tags: string[];
  cost: number | "X" | { base: number; embiggen: number };
  base: { text: string };
};

/** R1420: the cards of `set` a deck may hold once the set is previewed: every entry but its tokens and no card
    only a rule makes (R5497000), in catalog order. It keeps its own set filter instead of calling `poolFrom`
    because a play-through may deal a previewed set before it ships (R1420), which `poolFrom` would drop. */
export function deckableOf(catalog: Readonly<Record<string, CatalogRow>>, set: string): CatalogRow[] {
  return Object.values(catalog).filter((def) => def.set === set && isDeckableDef(def));
}

/** A card cast as it is drawn (Meditative #37 CN in a Bottle, §2.4, R58), never played from a hand: its play-through turn is that cast. */
export function castOnDraw(def: CatalogRow): boolean {
  return /^Cast on draw:/.test(def.base.text);
}

/** R1851003: Meditative #53 Prestige's base face De-Radiants a Radiant card, so its seat needs one in hand. */
export function needsRadiant(def: CatalogRow): boolean {
  return /De-Radiant a Radiant card/.test(def.base.text);
}

/** CN in a Bottle, which adds a random Radiant card to the hand: Prestige's source. */
export function radiantSource(def: CatalogRow): boolean {
  return castOnDraw(def) && /Add a random Radiant card to your hand/.test(def.base.text);
}

/** A seat's share of one game: few enough Units and backrow cards that its zones never fill. */
export const SEAT_SHARE = { units: 3, backrow: 2, cards: 7 } as const;

function share(def: CatalogRow): "units" | "backrow" | "spells" {
  if (def.type === "Unit") return "units";
  return def.type === "Spell" ? "spells" : "backrow";
}

/**
 * The next game's two decks out of the cards still to play, in catalog order, each seat within
 * SEAT_SHARE; a seat left with nothing holds `filler`, a card of a set that ships. A seat holding
 * Prestige is dealt `source` too, when given, unless it holds a Radiant source of its own.
 */
export function nextGame(cards: readonly CatalogRow[], filler: CatalogRow, source?: CatalogRow): [CatalogRow[], CatalogRow[]] {
  const seats: [CatalogRow[], CatalogRow[]] = [[], []];
  for (const def of cards) {
    const seat = seats.find((held) => {
      const kind = share(def);
      const cap = kind === "spells" ? SEAT_SHARE.cards : SEAT_SHARE[kind];
      return held.length < SEAT_SHARE.cards && held.filter((other) => share(other) === kind).length < cap;
    });
    seat?.push(def);
  }
  if (seats[1].length === 0) seats[1].push(filler);
  if (source !== undefined) {
    for (const held of seats) if (held.some(needsRadiant) && !held.some(radiantSource)) held.push(source);
  }
  return seats;
}

/** A card's printed price out of play (R65): an X card's is 0, an Embiggen card's its base price. */
export function printedCost(def: CatalogRow): number {
  if (typeof def.cost === "number") return def.cost;
  return def.cost === "X" ? 0 : def.cost.base;
}

/* the words */

/** A catalog id (`core-001`, `classicplus-t-ai-01`, `meditative-039-5`): never in a line a player reads. */
// [e2e card-id prefixes begin] — generated by `node scripts/refresh-e2e-prefixes.mjs` from every id segment in `crates/cards/catalog.json`; do not edit by hand (#6969).
const CATALOG_ID = /\b(?:battlegrounds|classic|classicplus|core|felinorsvshumans|infiniteassault|jlorejlards|meditative|meditativeplus|puzzlebox|stinkyscape|stinkyscapeplus|stinkyscapeplusplus|traininggrounds|vainglorious|vaingloriousplus)-(?:t-)?[0-9a-z]+(?:-[0-9a-z]+)?\b/;
// [e2e card-id prefixes end]
/** What a slip upstream prints: a value with no words. */
const LEAKS = /\bundefined\b|\bNaN\b|\bnull\b|\[object /;
/** A placeholder a text never filled ("{chance}"). */
const UNFILLED = /\{[A-Za-z_][^}]*\}/;
/** An engine identifier: camelCase (`jadeChanged`) or snake_case (`set_hand_cap`). */
const IDENTIFIER = /\b[a-z]+[A-Z][A-Za-z]*\b|\b[a-z]+_[a-z_]+\b/;

/**
 * Every way one line of the log fails to read as English: it opens with a capital (or a card's Chinese
 * name, R1301), and prints no id, no engine identifier and no unfilled value. Empty means it reads.
 */
export function englishProblems(line: string, where: string): string[] {
  const problems: string[] = [];
  const text = line.trim();
  if (text === "") return [`${where}: an empty line`];
  if (!/^[A-Z0-9㐀-鿿]/.test(text)) problems.push(`${where}: "${text}" does not open with a capital`);
  if (CATALOG_ID.test(text)) problems.push(`${where}: "${text}" prints a card id`);
  if (LEAKS.test(text) || /[{}]/.test(text)) problems.push(`${where}: "${text}" prints an unfilled value`);
  if (IDENTIFIER.test(text)) problems.push(`${where}: "${text}" prints an engine identifier`);
  return problems;
}

/**
 * The same for an inspect view, which is a card's face and notes rather than a sentence. A computed value (`CARD_VALUE`,
 * R280) prints in braces and may name a card, "{The Coin}" (R2476000), so its own outer braces are no placeholder's;
 * what they hold is read as the rest is (#8727).
 */
export function noteProblems(view: Element, where: string): string[] {
  const problems: string[] = [];
  const text = view.textContent ?? "";
  // A copy: the page's own nodes are React's.
  const unbraced = view.cloneNode(true) as Element;
  for (const value of unbraced.querySelectorAll(CARD_VALUE)) {
    value.textContent = (value.textContent ?? "").replace(/^\{(.*)\}$/s, "$1");
  }
  if (text.trim() === "") problems.push(`${where}: the inspect view is empty`);
  if (CATALOG_ID.test(text)) problems.push(`${where}: the inspect view prints a card id`);
  if (LEAKS.test(text) || UNFILLED.test(unbraced.textContent ?? "")) problems.push(`${where}: the inspect view prints an unfilled value`);
  return problems;
}
