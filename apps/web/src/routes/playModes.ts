// The Play hub's catalog of ways to play (#3729, R3729000, R9987000, SPEC §9.5): the three groups and each card's name,
// line, time and need, in one place, so the screen restates none of them (CLAUDE.md rule 9). Nothing here is a rule
// (rule 7): the modes' rules are the engine's and the server's, and these are the words that say what a card is.

import { LOADOUT_DECKS } from "@jackioh/engine/config";

import type { QueueMode } from "../net/api.ts";
import { MODE_LABEL } from "../net/liveGame.ts";
import { paths } from "../net/navigate.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { yourMoveWord } from "../game/countWords.ts";
import { playTestid } from "./playTestids.ts";
import { dailyConstants } from "../wasm/index.ts";
import type { ResetPeriod } from "../resetClock.ts";
import { ASSAULT_OPEN } from "../assault/config.ts";
import { PUZZLES_OPEN } from "../puzzles/config.ts";

/** R3729000: the hub's groups, in the order they are drawn. */
export type PlayGroup = "online" | "friends" | "solo";

export const PLAY_GROUPS: readonly PlayGroup[] = ["online", "friends", "solo"];

/** A group's heading, worded at render. */
export function groupLabel(group: PlayGroup): string {
  switch (group) {
    case "online":
      return t("Online");
    case "friends":
      return t("With friends");
    case "solo":
      return t("Solo");
  }
}

/** What a card does when it is pressed. */
export type PlayAction =
  | { kind: "queue"; mode: QueueMode }
  | { kind: "link"; href: string }
  | { kind: "lobby" }
  /** R10418000: the unranked queue, in the mode its panel picks. */
  | { kind: "casual" };

/** The cards, by id. */
export type PlayCardId =
  | "casual"
  | "bo1"
  | "bo3"
  | "random"
  | "battlegrounds"
  | "jlards"
  | "daily"
  | "lobby"
  | "challenge"
  | "practice"
  | "dungeon"
  | "assault"
  | "puzzles"
  | "tutorial";

/** A mode's own voice, a few words over its picture and beside its screen's title. What the mode is stays its line's to say. */
export function modeTag(id: PlayCardId): string {
  switch (id) {
    case "casual":
      return t("Nobody's counting.");
    case "bo1":
      return t("One deck. No excuses.");
    case "bo3":
      return t("Every deck has to earn it.");
    case "random":
      return t("Blame the dice.");
    case "battlegrounds":
      return t("Shop nicely. Fight dirty.");
    case "jlards":
      return t("Everything has a price.");
    case "daily":
      return t("Sleep on it.");
    case "lobby":
      return t("Knock first.");
    case "challenge":
      return t("Settle it.");
    case "practice":
      return t("Nobody's watching.");
    case "dungeon":
      return t("Getting in is the easy part.");
    case "assault":
      return t("It's a long way down.");
    case "puzzles":
      return t("It's right in front of you.");
    case "tutorial":
      return t("Start on page one.");
  }
}

export type PlayCard = {
  id: PlayCardId;
  group: PlayGroup;
  name: string;
  /** `modeTag`'s words. */
  tag: string;
  /** A few words on what it is, or null where its name says it (R9987000). */
  line: string | null;
  /** How long a game takes, as a short phrase; null where the line says it. */
  time: string | null;
  /** What it takes to start, or null where it takes nothing. */
  needs: string | null;
  /** R9987002: what turns over, for the tag that says when; null for a mode that never does. */
  resets: ResetPeriod | null;
  /** The words on the panel's button, which does the card's action. */
  go: string;
  testid: string;
  action: PlayAction;
  /** R10420005: shown to a guest and closed to them; the card says so and its button is a sign-in. */
  needsAccount?: true;
};

/**
 * How long one game of a card takes, in minutes, shortest and longest: what a player should plan for, a
 * presentation estimate and no rule (the spec fixes only the 45 to 90 s turn clock, R10197000, and the 120 minute ceiling, §2.8).
 * The daily card has none: its line says how long a move may take (`DAILY_TIME_PER_MOVE_DAYS`).
 */
export const GAME_MINUTES: Readonly<Record<Exclude<PlayCardId, "daily">, readonly [number, number]>> = {
  casual: [10, 20],
  bo1: [10, 20],
  bo3: [25, 50],
  random: [10, 20],
  battlegrounds: [15, 30],
  jlards: [10, 20],
  lobby: [10, 20],
  challenge: [10, 20],
  practice: [10, 20],
  dungeon: [20, 40],
  assault: [20, 40],
  puzzles: [2, 10],
  tutorial: [3, 5],
};

/** R3729000: the testid of each card (`playTestid`); `e2e/support/testids.ts` mirrors them. */
export const PLAY_CARD_TESTID: Readonly<Record<PlayCardId, string>> = {
  casual: playTestid.casual,
  bo1: playTestid.modeBo1,
  bo3: playTestid.modeBo3,
  random: playTestid.modeRandom,
  battlegrounds: playTestid.battlegrounds,
  jlards: playTestid.modeJlards,
  daily: playTestid.daily,
  lobby: playTestid.lobby,
  challenge: playTestid.challenge,
  practice: playTestid.practice,
  dungeon: playTestid.dungeon,
  assault: "play-assault",
  puzzles: playTestid.puzzles,
  tutorial: playTestid.tutorial,
};

/** A game's time as a card says it: "10–20 min". */
export function minutesText([min, max]: readonly [number, number]): string {
  return t("{min}–{max} min", { min: formatNumber(min), max: formatNumber(max) });
}

/** What the Daily card is: "1 to 14 days a move", from the shortest and longest time per move. */
function dailyLine(): string {
  const days = dailyConstants().DAILY_TIME_PER_MOVE_DAYS;
  const min = days[0];
  const max = days.at(-1);
  if (min === undefined || max === undefined) return t("A move every few days");
  return t("{min} to {max} days a move", { min: formatNumber(min), max: formatNumber(max) });
}

export type PlayCardsOptions = {
  /** A visitor with no account sees the solo cards only, unless `guests`. */
  signedIn: boolean;
  /** R10420004: whether guest play is on: Casual is among the cards, and a visitor sees them all (R10420005). */
  guests?: boolean;
  /** #3727: the daily games waiting on the player. */
  dailyWaiting: number;
  /** Whether the server has Battlegrounds open (R9262000): unsaid, the hub does not mention it. */
  battlegrounds?: boolean;
  /** As `battlegrounds`, for Jlore Jlards (R10378000). */
  jlards?: boolean;
};

/** What a guest plays with no account (R10418000, R10419000, R10421004, R10637000), solo aside. */
const GUEST_CARDS: readonly PlayCardId[] = ["casual", "battlegrounds", "jlards", "lobby"];

/** `card` as a guest sees it: theirs to play, or a way to sign in. */
function forGuest(card: PlayCard): PlayCard {
  if (card.group === "solo" || GUEST_CARDS.includes(card.id)) return card;
  return { ...card, needs: t("An account"), go: t("Sign in"), action: { kind: "link", href: paths.login }, needsAccount: true };
}

/**
 * R3729000: the hub's cards in their groups' order. A visitor gets the solo cards, or every card while guests may
 * play, and nothing that calls the engine's module, since the signed-out hub does not wait for it.
 */
export function playCards({ signedIn, guests = false, dailyWaiting, battlegrounds = false, jlards = false }: PlayCardsOptions): readonly PlayCard[] {
  const solo: readonly PlayCard[] = [
    {
      id: "practice",
      group: "solo",
      name: t("Practice"),
      tag: modeTag("practice"),
      line: t("Against the AI"),
      time: minutesText(GAME_MINUTES.practice),
      needs: null,
      resets: null,
      go: t("Play"),
      testid: PLAY_CARD_TESTID.practice,
      action: { kind: "link", href: paths.practice },
    },
    {
      id: "dungeon",
      group: "solo",
      name: t("Dungeon run"),
      tag: modeTag("dungeon"),
      line: t("Build your deck as you go"),
      time: minutesText(GAME_MINUTES.dungeon),
      needs: null,
      resets: null,
      go: t("Play"),
      testid: PLAY_CARD_TESTID.dungeon,
      action: { kind: "link", href: paths.dungeon },
    },
    ...(ASSAULT_OPEN
      ? [
          {
            id: "assault" as const,
            group: "solo" as const,
            // #8350: the card opens The Tower, whose first version is the Infinite Assault.
            name: t("The Tower"),
            tag: modeTag("assault"),
            line: t("Climb a tower of AI-made bosses"),
            time: minutesText(GAME_MINUTES.assault),
            needs: null,
            resets: "week" as const,
            go: t("Play"),
            testid: PLAY_CARD_TESTID.assault,
            action: { kind: "link" as const, href: paths.tower },
          },
        ]
      : []),
    ...(PUZZLES_OPEN
      ? [
          {
            id: "puzzles" as const,
            group: "solo" as const,
            name: t("Puzzles"),
            tag: modeTag("puzzles"),
            line: t("Find the winning turn"),
            time: minutesText(GAME_MINUTES.puzzles),
            needs: null,
            resets: "day" as const,
            go: t("Play"),
            testid: PLAY_CARD_TESTID.puzzles,
            action: { kind: "link" as const, href: paths.puzzles },
          },
        ]
      : []),
    {
      id: "tutorial",
      group: "solo",
      name: t("Tutorial"),
      tag: modeTag("tutorial"),
      line: null,
      time: minutesText(GAME_MINUTES.tutorial),
      needs: null,
      resets: null,
      go: t("Play"),
      testid: PLAY_CARD_TESTID.tutorial,
      action: { kind: "link", href: paths.tutorial },
    },
  ];
  if (!signedIn && !guests) return solo;
  // R9959000, R10378000: Best of 1, All random, Battlegrounds and Jlore Jlards come first in Online, Conquest after them.
  const queue = (id: "bo1" | "bo3" | "random", line: string, needs: string | null, go: string): PlayCard => ({
    id,
    group: "online",
    name: t(MODE_LABEL[id]),
    tag: modeTag(id),
    line,
    time: minutesText(GAME_MINUTES[id]),
    needs,
    resets: null,
    go,
    testid: PLAY_CARD_TESTID[id],
    action: { kind: "queue", mode: id },
  });
  const casual: PlayCard = {
    id: "casual",
    group: "online",
    name: t("Casual"),
    tag: modeTag("casual"),
    line: t("No rank at stake"),
    time: minutesText(GAME_MINUTES.casual),
    needs: null,
    resets: null,
    go: t("Play"),
    testid: PLAY_CARD_TESTID.casual,
    action: { kind: "casual" },
  };
  const cards: readonly PlayCard[] = [
    // A guest's own comes first; an account's stands beside the ranked ones.
    ...(guests && !signedIn ? [casual] : []),
    queue("bo1", t("One game, ranked"), t("One saved deck"), t("Choose a deck")),
    queue("random", t("Both players get a random deck"), null, t("Play")),
    ...(guests && signedIn ? [casual] : []),
    ...(battlegrounds
      ? [
          {
            id: "battlegrounds" as const,
            group: "online" as const,
            name: t("Battlegrounds"),
            tag: modeTag("battlegrounds"),
            line: t("Auto-battler, last one standing wins"),
            time: minutesText(GAME_MINUTES.battlegrounds),
            needs: null,
            resets: null,
            go: t("Play"),
            testid: PLAY_CARD_TESTID.battlegrounds,
            action: { kind: "link" as const, href: paths.battlegrounds },
          },
        ]
      : []),
    ...(jlards
      ? [
          {
            id: "jlards" as const,
            group: "online" as const,
            name: t("Jlore Jlards"),
            tag: modeTag("jlards"),
            line: t("Buy your deck from a shared shop"),
            time: minutesText(GAME_MINUTES.jlards),
            needs: null,
            resets: null,
            go: t("Play"),
            testid: PLAY_CARD_TESTID.jlards,
            action: { kind: "link" as const, href: paths.jlards },
          },
        ]
      : []),
    queue(
      "bo3",
      t("Win once with each of {count} decks", { count: formatNumber(LOADOUT_DECKS) }),
      t("A trio of decks"),
      t("Choose a trio"),
    ),
    {
      id: "daily",
      group: "online",
      name: t("Daily games"),
      tag: modeTag("daily"),
      line: !signedIn ? t("A move every few days") : dailyWaiting > 0 ? yourMoveWord(dailyWaiting) : dailyLine(),
      time: null,
      needs: null,
      resets: null,
      go: t("Open"),
      testid: PLAY_CARD_TESTID.daily,
      action: { kind: "link", href: paths.daily },
    },
    {
      id: "lobby",
      group: "friends",
      name: t("Private lobby"),
      tag: modeTag("lobby"),
      line: t("Share a code to play"),
      time: minutesText(GAME_MINUTES.lobby),
      needs: null,
      resets: null,
      go: t("Open"),
      testid: PLAY_CARD_TESTID.lobby,
      action: { kind: "lobby" },
    },
    {
      id: "challenge",
      group: "friends",
      name: t("Challenge a friend"),
      tag: modeTag("challenge"),
      // R9987000: the panel says how many friends are online in its place once it has read them (`PlayDetail.tsx`).
      line: t("Play someone on your friends list"),
      time: minutesText(GAME_MINUTES.challenge),
      needs: null,
      resets: null,
      go: t("Choose a friend"),
      testid: PLAY_CARD_TESTID.challenge,
      action: { kind: "link", href: paths.together },
    },
    ...solo,
  ];
  return signedIn ? cards : cards.map(forGuest);
}
