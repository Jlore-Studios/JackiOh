// R2533000: the lesson suites' check on the AI's plays, on hand-made steps, so every pull request runs both of
// its directions whatever cards the random games happen to reach.

import { describe, expect, it } from "vitest";

import { beginGame, createGame, type GameState } from "@jackioh/engine";
import type { Action, ActionBody, GameEvent, PlayerId } from "@jackioh/shared";

import { barredPlaysIn, type Step } from "./barredPlays.ts";
import { lessonById, lessonHandicaps } from "./lessons.ts";

const HUMAN: PlayerId = "p1";
const AI: PlayerId = "p2";
/** VG #215.4 Coldsnap: another set's, so barred. */
const BARRED = "vainglorious-215-4";
/** TG #1 Spikey Steven, a Common, and TG #37 Seance, a Legendary. */
const ALLOWED = "traininggrounds-001";
const LEGENDARY = "traininggrounds-037";
const CARD = "c900";

type Pile = "hand" | "graveyard" | "resolving";

const lesson = lessonById("finale");
if (lesson === undefined) throw new Error("no finale");
const { human, ai } = lessonHandicaps(lesson);
const start = beginGame(
  createGame({ seed: lesson.seed, decks: [lesson.humanDeck, lesson.aiDeck], handicaps: { [HUMAN]: human, [AI]: ai } }),
).state;

/** The opening state, with `CARD` in one of `player`'s piles when named. */
function board(pile?: Pile, defId = BARRED, player: PlayerId = AI): GameState {
  const state = structuredClone(start);
  const model = state.players[AI].hand[0];
  if (model === undefined) throw new Error("the AI is dealt no card");
  if (pile !== undefined) state.players[player][pile].push({ ...model, id: CARD, defId, owner: player, controller: player });
  return state;
}

function step(playerId: PlayerId, body: ActionBody, events: GameEvent[], before = board(), after = board()): Step {
  const action: Action = { ...body, playerId, nonce: "n" };
  return { action, events, before, after };
}

type Played = Extract<GameEvent, { type: "cardPlayed" }>;
const played = (more: Partial<Played> = {}): Played => ({
  type: "cardPlayed",
  player: AI,
  instanceId: CARD,
  defId: BARRED,
  costPaid: 0,
  ...more,
});

const PLAY: ActionBody = { type: "play", instanceId: CARD };
const ACTIVATE: ActionBody = { type: "activate", instanceId: "c1" };
const END: ActionBody = { type: "endTurn" };
const ANSWER: ActionBody = { type: "answer", choiceId: "q1", selection: [] };
const drawn: GameEvent = { type: "drawn", player: AI, instanceId: CARD, defId: BARRED };
const discarded: GameEvent = { type: "discarded", instanceId: CARD, defId: BARRED, owner: AI };
const buried: GameEvent = { type: "enteredGraveyard", instanceId: CARD, defId: BARRED, owner: AI };

describe("R2533000 the check that the AI plays only its own cards", () => {
  it("R2533000 a card the human's effect casts for the AI is not the AI's play", () => {
    expect(barredPlaysIn([step(HUMAN, ACTIVATE, [played()])], AI)).toEqual([]);
    // Nor when the cast asks and its `cardPlayed` comes with the answer.
    const asked = [
      step(HUMAN, ACTIVATE, [], board(), board("resolving")),
      step(AI, ANSWER, [played()], board("resolving")),
    ];
    expect(barredPlaysIn(asked, AI)).toEqual([]);
  });

  it("R2533000 a deck cast is left alone, though it carries onDraw", () => {
    expect(barredPlaysIn([step(HUMAN, ACTIVATE, [played({ onDraw: true })])], AI)).toEqual([]);
  });

  it("R2533000 a card that left the AI's hand before an effect cast it is left alone", () => {
    const left: GameEvent[] = [
      { type: "shuffledIn", player: AI, instanceId: CARD, defId: BARRED, position: 0 },
      { type: "stolen", instanceId: CARD, defId: BARRED, from: AI, to: HUMAN, zone: "hand" },
      { type: "exiled", instanceId: CARD, defId: BARRED, owner: AI },
      buried,
    ];
    for (const event of left) {
      expect(barredPlaysIn([step(HUMAN, ACTIVATE, [event, played()], board("hand"))], AI), event.type).toEqual([]);
    }
    // An effect's cast out of the graveyard, no Cast on Discard.
    expect(barredPlaysIn([step(HUMAN, ACTIVATE, [discarded, buried, played()], board("hand"))], AI)).toEqual([]);
  });

  const caught: readonly (readonly [string, Step[]])[] = [
    ["played from the hand", [step(AI, PLAY, [played()], board("hand"))]],
    ["set face-down under a fresh id", [step(AI, PLAY, [played({ instanceId: "c901", formerId: CARD })], board("hand"))]],
    ["drawn and cast in one step", [step(AI, END, [drawn, played({ onDraw: true })])]],
    [
      "added to the hand and cast in one step",
      [step(HUMAN, ACTIVATE, [{ type: "addedToHand", player: AI, instanceId: CARD, defId: BARRED }, played()])],
    ],
    [
      "bounced to the hand and cast in one step",
      [step(HUMAN, ACTIVATE, [{ type: "bounced", instanceId: CARD, defId: BARRED, owner: AI }, played()])],
    ],
    [
      "stolen to the hand and cast in one step",
      [step(AI, ACTIVATE, [{ type: "stolen", instanceId: CARD, defId: BARRED, from: HUMAN, to: AI, zone: "hand" }, played()])],
    ],
    ["cast out of the hand by the human's effect", [step(HUMAN, ACTIVATE, [played()], board("hand"))]],
    ["played from the graveyard", [step(AI, PLAY, [played({ from: "graveyard" })], board("graveyard"))]],
    ["Cast on Discard", [step(HUMAN, ACTIVATE, [discarded, buried, played({ onDraw: true })], board("hand"))]],
    [
      "Cast on Discard after a prompt",
      [
        step(HUMAN, ACTIVATE, [discarded, buried], board("hand"), board("graveyard")),
        step(HUMAN, ANSWER, [played({ onDraw: true })], board("graveyard")),
      ],
    ],
    [
      "played from the hand, its cardPlayed after a prompt",
      [step(AI, PLAY, [], board("hand"), board("resolving")), step(AI, ANSWER, [played()], board("resolving"))],
    ],
  ];
  it.each(caught)("R2533000 a barred card out of the AI's hand is still caught: %s", (_, steps) => {
    expect(barredPlaysIn(steps, AI)).toEqual([BARRED]);
  });

  it("R2533000 a Legendary Training Grounds card out of the AI's hand is caught", () => {
    const steps = [step(AI, PLAY, [played({ defId: LEGENDARY })], board("hand", LEGENDARY))];
    expect(barredPlaysIn(steps, AI)).toEqual([LEGENDARY]);
  });

  it("R2533000 the AI's Training Grounds cards and the human's plays are never listed", () => {
    const steps = [
      step(AI, PLAY, [played({ defId: ALLOWED })], board("hand", ALLOWED)),
      step(HUMAN, PLAY, [played({ player: HUMAN })], board("hand", BARRED, HUMAN)),
    ];
    expect(barredPlaysIn(steps, AI)).toEqual([]);
  });
});
