// Spec 36's tests: every Meditative card played once through the browser, with the set previewed (#552, MN09).
// Its files each play every PARTS-th card, as spec 46's do its sizes (#10196): one file ran past its stall limit
// (support/stallWatch.ts) once every burst was waited out (#10457).
// The cards come from the catalog at run time (`crates/cards/catalog.json`): every Meditative entry a deck may hold
// once the set is previewed (R1420), so a card a later part adds is played the day it lands. They are dealt a few a
// seat (playthrough.ts `SEAT_SHARE`, so no row fills) into seeded /dev/hotseat games that preview the set
// (`cy.seedGame`'s `preview`), and played by that file's driver. A card cast as it is drawn (Meditative #37 CN in a
// Bottle, R58) is done once it lands in a graveyard. Prestige (Meditative #53, R1851003) De-Radiants a Radiant card, so
// its seat is dealt CN in a Bottle too, which leaves a Radiant card in hand.
// After every play the animations and cues (SPEC §10.11) have run, the log reads as English once it names the card
// played (`englishProblems`; a card shown in Chinese is named in Chinese, R1301), and the card's hover preview prints no
// id or unfilled value (`noteProblems`). Each prompt a card opens is answered through the board, under the kind the view
// gives it (`data-prompt-kind`). A card counts as played once those checks pass, so a game's retry deals a card that
// failed them again (#5001): a retry restores `remaining` as the game began, so it replays the same game (#5556).

import {
  castOnDraw,
  deckableOf,
  englishProblems,
  nextGame,
  noteProblems,
  GAME_OVER,
  owedPromptKind,
  playStep,
  printedCost,
  radiantSource,
  type CatalogRow,
  type PlayStep,
} from "./playthrough.ts";
import { constants, timeouts } from "./config.ts";
import { GAME, LOG_CARD, cardId, handCardId, handRegionId, ts } from "./testids.ts";
import type { JackiOhDevHandle } from "./types.ts";
import { INSPECT_HOVER } from "../../apps/web/src/cards/inspect/testids.ts";
import { testid as gameTestid } from "../../apps/web/src/game/contract.ts";

/** Where the catalog sits, from e2e/ (Cypress's project root), read at run time. */
const CATALOG_PATH = "../crates/cards/catalog.json";
/** The set under test, and the set that ships whose first card fills a seat left with none. */
const SET = "Meditative";
const FILLER_SET = "Core";
/** More games than the set needs, so a card turned away in one game still has another; spare ones pass at once. */
const MAX_GAMES = 12;
/** The files that share the set between them, each `meditativePlayThrough(part)`. */
const PARTS = 3;
/** A game stops after this many player-turns (§10.1's count) and leaves what it did not play to the next one. */
const TURN_LIMIT = 12;
/** Steps one game may take: moves, answers and hand-overs together. */
const STEP_BUDGET = 400;
/** R180, R290: a hero no game here can kill, so every game lasts until its cards are played. */
const HERO_HEALTH = 999;
const HAND_CARD = '[data-testid^="hand-card-"]';

type Handle = Parameters<typeof playStep>[0];

/** The deckable Meditative cards, and those not yet played (or, for a Cast on draw card, not yet cast). */
let cards: CatalogRow[] = [];
let filler: CatalogRow | undefined;
let source: CatalogRow | undefined;
const remaining = new Set<string>();
/** `remaining` as each game began, by game index: a retry restores it and so replays the same game (#5556). */
const begun = new Map<number, Set<string>>();

/** The dearest price a card can ask, an Embiggen card's bigger one included. */
function ceiling(def: CatalogRow): number {
  return typeof def.cost === "object" ? Math.max(def.cost.base, def.cost.embiggen) : printedCost(def);
}

/** R180: every card in the opening hand, mana for the dearest from turn 1, and an unkillable hero. */
function handicapFor(size: number, mana: number) {
  const [opening] = constants.OPENING_DRAW;
  return { deckSize: size, manaBonus: mana, manaCap: mana, extraOpeningCards: Math.max(0, size - opening), extraDrawsPerTurn: 0, heroHealth: HERO_HEALTH };
}

/**
 * One game: the cards it deals that are still to play, those of them cast as they are drawn, and the
 * end steps that say nothing more can come.
 */
type Game = { label: string; toPlay: Set<string>; arrivals: CatalogRow[]; emptyEnds: number };

/** The cards in either graveyard, by definition id: where a card cast as it was drawn lands. */
function graveyardDefIds(handle: JackiOhDevHandle): Set<string> {
  const ids = new Set<string>();
  for (const seat of ["p1", "p2"] as const) {
    const side = handle.state.players[seat] as { graveyard?: { defId: string }[] };
    for (const card of side.graveyard ?? []) ids.add(card.defId);
  }
  return ids;
}

/**
 * A log line naming the card, by the button that opens it: the play's own line, or, when the play logs more lines than
 * the log mounts (#4614; Occidentless Mandate's board of destroyed units), a later one, its "went to your graveyard". A
 * draw names no card ("drew a card"), so a line naming it before the play takes an effect that shows it.
 */
function namingLine(defId: string): string {
  return `${ts(gameTestid.log)} ${ts(LOG_CARD)}[data-def-id="${defId}"]`;
}

function afterPlay(game: Game, step: Extract<PlayStep, { kind: "play" }>): void {
  cy.settled();
  // The log follows the board a render behind (#3633), so a read straight after the play missed its lines (#5001).
  cy.get(namingLine(step.defId), { timeout: timeouts.view }).should("exist");
  cy.get(`${ts(gameTestid.log)} .log-line`).then(($lines) => {
    const problems = [...new Set([...$lines].flatMap((line) => englishProblems(line.textContent ?? "", `${game.label}, after ${step.defId}`)))];
    expect(problems, `the log after ${step.defId}`).to.deep.equal([]);
  });
  cy.get("body").then(($body) => {
    $body.find(".hero-jade").each((_, badge) => {
      expect(badge.textContent ?? "", "the Jade Counter badge is a number").to.match(/^\d+$/);
      expect(badge.getAttribute("title"), "the Jade Counter badge says what it counts").to.eq("Jade Counter");
    });
    if ($body.find(ts(cardId(step.instanceId))).length === 0) return;
    readInspect(ts(cardId(step.instanceId)), `${step.defId} on the field`);
  });
}

function readInspect(selector: string, where: string): void {
  cy.get(selector).first().trigger("pointerover", { pointerType: "mouse", force: true });
  cy.get("body", { timeout: timeouts.view }).should(($body) => {
    const hover = $body.find(ts(INSPECT_HOVER));
    expect(hover.length, `${where}'s hover preview opens`).to.be.greaterThan(0);
    expect(hover.toArray().flatMap((view) => noteProblems(view, `${where}'s inspect view`))).to.deep.equal([]);
  });
  cy.get(selector).first().trigger("pointerout", { pointerType: "mouse", force: true });
  cy.get(ts(INSPECT_HOVER)).should("not.exist");
}

/**
 * Whether the game is done with: every card played, a card won it (a Wincon: the cards it did not
 * play go to the next game), a turn past the limit, or two empty-handed ends with empty decks.
 */
function finished(game: Game, step: PlayStep): boolean {
  if (game.toPlay.size === 0) return true;
  if (step.kind === "over") return true;
  if (step.kind !== "end") return false;
  game.emptyEnds = step.held.length === 0 && step.deck === 0 ? game.emptyEnds + 1 : 0;
  return step.turn > TURN_LIMIT || game.emptyEnds >= 2;
}

function drive(game: Game, budget: number): void {
  if (budget <= 0 || game.toPlay.size === 0) return;
  cy.settled();
  cy.jackioh().then((handle: JackiOhDevHandle) => {
    // A prompt the step will answer: wait on the prompt itself, which the board draws with its view (#617).
    const owed = owedPromptKind(handle as Handle);
    if (owed !== null) cy.get(`[data-testid="prompt-modal"][data-prompt-kind="${owed}"]`, { timeout: timeouts.view }).should("exist");
    cy.document({ log: false }).then((doc) => {
      const step = playStep(handle as Handle, game.toPlay, doc);
      Cypress.log({ name: "step", message: `${game.label}: ${JSON.stringify(step)}` });
      if (step.kind === "over" && step.why !== GAME_OVER) throw new Error(`${game.label}: ${step.why}`);
      if (step.kind === "answer") {
        expect(step.error, `${game.label}: the ${step.promptKind} answer`).to.eq(null);
        expect(step.shown, `${game.label}: the board shows the ${step.promptKind} prompt the view holds`).to.eq(step.drawn);
      }
      if (step.kind === "play") {
        expect(step.error, `${game.label}: playing ${step.defId}`).to.eq(null);
        game.toPlay.delete(step.defId);
        afterPlay(game, step);
        // Counted as played only once its checks pass, so a retry of this game deals it again (#5001).
        cy.then(() => remaining.delete(step.defId));
      }
      const graveyard = graveyardDefIds(handle);
      for (const def of game.arrivals) {
        if (!graveyard.has(def.id)) continue;
        game.toPlay.delete(def.id);
        remaining.delete(def.id);
      }
      if (finished(game, step)) return;
      drive(game, budget - 1);
    });
  });
}

/** The seat's own hand in its newest view, as testids, in the order the board draws it. */
function handCardIds(handle: Handle): string[] {
  const hand = (handle.view() as unknown as { you: { hand: { instanceId: string }[] | { count: number } } }).you.hand;
  return Array.isArray(hand) ? hand.map((card) => handCardId(card.instanceId)) : [];
}

/**
 * Every card left in either hand opens a preview that reads. The ids are the seat's newest view's, which the board
 * shows once the game's last step has run its burst (#659).
 */
function readHands(): void {
  for (const seat of ["p1", "p2"] as const) {
    cy.jackioh().then((handle) => {
      handle.setSeat?.(seat);
    });
    cy.settled();
    cy.get(ts(GAME), { timeout: timeouts.view }).should("have.attr", "data-viewer", seat);
    cy.jackioh().then((handle) => {
      const ids = handCardIds(handle as Handle);
      cy.get(ts(handRegionId("you")), { timeout: timeouts.view }).should(($hand) => {
        const drawn = $hand
          .find(HAND_CARD)
          .toArray()
          .map((card) => card.getAttribute("data-testid") ?? "");
        expect(drawn, `${seat}'s hand on the board is its view's`).to.deep.equal(ids);
      });
      for (const id of ids) readInspect(ts(id), `${seat}'s ${id}`);
    });
  }
}

/** Part `part` of PARTS: the cards at every PARTS-th place of the set, by the catalog's order. */
export function meditativePlayThrough(part: number): void {
  describe(`36 — every Meditative card plays once on /dev/hotseat with the set previewed, part ${String(part + 1)} of ${String(PARTS)}`, () => {
    before(() => {
      cy.readFile(CATALOG_PATH, { log: false }).then((catalog: Record<string, CatalogRow>) => {
        const set = deckableOf(catalog, SET);
        cards = set.filter((_, at) => at % PARTS === part);
        filler = deckableOf(catalog, FILLER_SET)[0];
        // Out of the whole set: Prestige needs it in whichever part it falls.
        source = set.find(radiantSource);
        remaining.clear();
        begun.clear();
        for (const def of cards) remaining.add(def.id);
      });
    });

    it("the premise: the catalog holds the set, and a card of a set that ships stands by to fill a seat", () => {
      expect(cards.length, `the deckable ${SET} cards`).to.be.greaterThan(0);
      expect(filler, `a deckable ${FILLER_SET} card`).to.not.eq(undefined);
    });

    for (let index = 1; index <= MAX_GAMES; index += 1) {
      it(`game ${String(index)}: the cards still to play are played, each settling, logged in English and inspected`, () => {
        // A retry deals the game its first attempt dealt, so a fault that depends on the deal fails both (#5556).
        const atStart = begun.get(index);
        if (atStart === undefined) begun.set(index, new Set(remaining));
        else {
          remaining.clear();
          for (const id of atStart) remaining.add(id);
        }
        if (remaining.size === 0 || filler === undefined) return;
        const [a, b] = nextGame(
          cards.filter((def) => remaining.has(def.id)),
          filler,
          source,
        );
        const dealt = [...a, ...b];
        const mana = Math.max(constants.MAX_MANA, ...dealt.map(ceiling));
        const game: Game = {
          label: `game ${String(index)}`,
          toPlay: new Set(dealt.filter((def) => remaining.has(def.id)).map((def) => def.id)),
          arrivals: dealt.filter((def) => remaining.has(def.id) && castOnDraw(def)),
          emptyEnds: 0,
        };
        const played = `${String(part)}-${String(index)}`;
        const [idA, idB] = [`36-game-${played}-a`, `36-game-${played}-b`];
        cy.seedGame({
          seed: `meditative-play-through-${played}`,
          a: idA,
          b: idB,
          decks: {
            [idA]: { cards: a.map((def) => def.id), handicap: handicapFor(a.length, mana) },
            [idB]: { cards: b.map((def) => def.id), handicap: handicapFor(b.length, mana) },
          },
          preview: [SET],
          // The driver answers both mulligans itself, keeping every card.
          mulligan: "manual",
        });
        drive(game, STEP_BUDGET);
        readHands();
        cy.replayCheck(`36-meditative-play-through-${played}`);
      });
    }

    it("every deckable Meditative card was played, or was cast as it was drawn", () => {
      expect([...remaining], "cards no game played").to.deep.equal([]);
    });
  });
}
