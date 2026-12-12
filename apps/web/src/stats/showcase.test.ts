// R1584000: which stats the floor's showcase shows, and the words for each. R1743000: the other
// twenty-five, the tokens every stat passes over, and the bag the showcase draws its order from.
// R2649000: the thirty on the game's own mechanics.

import catalogJson from "@jackioh/cards/catalog.json";
import type { CardDefs } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { formatNumber, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { shippedPool, type RandomSource } from "../routes/landingFan.ts";
import { seeded } from "../test/random.ts";
import { SHOWCASE_MIN_PLAYS } from "./config.ts";
import { CARD_COUNTERS, EMPTY_STATS, NO_COUNTS, type CardCounter, type CardCounters, type PlayerStats } from "./model.ts";
import type { PocketPick } from "./pocketPick.ts";
import {
  EMPTY_BAG,
  SHOWCASE_KEYS,
  animationFor,
  nextInBag,
  pocketLine,
  pocketStat,
  recordLine,
  showcaseStats,
  type ShowcaseBag,
  type ShowcaseKey,
  type ShowcaseStat,
} from "./showcase.ts";
import type { StageAnimation } from "./showcaseStage.ts";

const CATALOG = catalogJson as unknown as CardDefs;

beforeEach(() => {
  resetLocaleForTests();
});
afterEach(() => {
  resetLocaleForTests();
});

/** A tally of 12 games with each card's counters as given (the rest 0). */
function tally(cards: Record<string, Partial<CardCounters>>, games = 12, over: Partial<PlayerStats> = {}): PlayerStats {
  return {
    ...EMPTY_STATS,
    games,
    wins: 7,
    losses: 4,
    draws: 1,
    ...over,
    cards: Object.fromEntries(Object.entries(cards).map(([id, counts]) => [id, { ...NO_COUNTS, ...counts }])),
  };
}

const PICK: PocketPick = { id: "core-005", playerRate: 0.8, baseRate: 0.2 };

const ALL = tally({
  "core-001": { defeated: 5, allured: 2, played: 9, playedAgainst: 8, destroyed: 6, seen: 12, lethal: 3, sprung: 4, survived: 7, playedInWin: 9 },
  "core-002": { defeated: 1, played: 2 },
});

function keys(stats: PlayerStats, pocket: PocketPick | null = null): ShowcaseKey[] {
  return showcaseStats(stats, pocket, seeded(1)).map((stat) => stat.key);
}

describe("R1584000 showcaseStats", () => {
  it("R1584000 the stats come in table order, each with its top card, title and line", () => {
    const stats = showcaseStats(ALL, PICK, seeded(1)).slice(0, 10);
    expect(stats.map((stat) => stat.key)).toEqual([
      "toppled",
      "coveted",
      "pocketPick",
      "faithful",
      "nemesis",
      "fallen",
      "record",
      "lastLaugh",
      "springloaded",
      "survivor",
    ]);
    expect(stats.map((stat) => stat.title())).toEqual([
      "Most toppled",
      "Most coveted",
      "Pocket pick",
      "Old faithful",
      "Arch-Nemesis",
      "Fallen hero",
      "The record",
      "Last laugh",
      "Springloaded",
      "Survivor",
    ]);
    expect(stats.map((stat) => stat.line())).toEqual([
      "taken down 5×",
      "stolen 2×",
      "you play it 4× as often as everyone else",
      "played 9×",
      "played against you 8×",
      "lost 6×",
      "12 games: 7 won, 4 lost, 1 drawn (58% won)",
      "dealt the winning blow 3×",
      "sprung 4×",
      "standing at the end of a win 7×",
    ]);
    expect(stats.map((stat) => stat.cardId)).toEqual(Array.from({ length: 10 }, (_unused, i) => (i === 2 ? "core-005" : "core-001")));
    expect(stats.map((stat) => [stat.animation, stat.side])).toEqual([
      ["death", "opponent"],
      ["allure", "you"],
      ["trap", "you"],
      ["entrance", "you"],
      ["lunge", "opponent"],
      ["death", "you"],
      ["radiant", "you"],
      ["lunge", "you"],
      ["trap", "you"],
      ["shield", "you"],
    ]);
  });

  it("R1584000 a stat with no data is skipped, and no games show nothing", () => {
    expect(showcaseStats(EMPTY_STATS, PICK, seeded(1))).toEqual([]);
    expect(showcaseStats(tally({ "core-001": { defeated: 3 } }, 0), PICK, seeded(1))).toEqual([]);
    expect(keys(tally({ "core-001": { played: 2, seen: 5 }, "core-002": { played: 0 } }))).toEqual([
      "faithful",
      "familiarFace",
      "explorer",
      "collector",
    ]);
    expect(keys(tally({}))).toEqual([]);
    // The Pocket Pick is left out until its request answers, and when its card is not in the catalog.
    expect(keys(tally({ "core-001": { played: 2 } }), null)).toEqual(["faithful", "explorer"]);
    expect(keys(tally({ "core-001": { played: 2 } }), { ...PICK, id: "gone-001" })).toEqual(["faithful", "explorer"]);
  });

  it("R1584000 the card of a counter is the one with its most, a tie going to the lower id", () => {
    const stats = showcaseStats(tally({ "core-009": { played: 4 }, "core-003": { played: 4 }, "core-001": { played: 2 } }), null, seeded(1));
    expect(stats[0]?.cardId).toBe("core-003");
    expect(stats[0]?.line()).toBe("played 4×");
  });

  it("R1584000 a card the catalog no longer holds is passed over for the next", () => {
    const stats = showcaseStats(tally({ "gone-001": { played: 9 }, "core-002": { played: SHOWCASE_MIN_PLAYS } }), null, seeded(1));
    expect(stats.map((stat) => [stat.key, stat.cardId, stat.line()])).toEqual([
      ["faithful", "core-002", `played ${String(SHOWCASE_MIN_PLAYS)}×`],
      ["unbreakable", "core-002", `played ${String(SHOWCASE_MIN_PLAYS)}×, never destroyed`],
      ["explorer", "core-002", "1 different card played"],
    ]);
    expect(keys(tally({ "gone-001": { played: 9 } }))).toEqual([]);
  });

  it("R1584000 the Pocket Pick line is the ratio to a tenth, or nobody else at a base rate of 0", () => {
    expect(pocketLine({ id: "core-005", playerRate: 0.8, baseRate: 0.2 })).toBe("you play it 4× as often as everyone else");
    expect(pocketLine({ id: "core-005", playerRate: 0.7, baseRate: 0.5 })).toBe("you play it 1.4× as often as everyone else");
    expect(pocketLine({ id: "core-005", playerRate: 0.3, baseRate: 0 })).toBe("nobody else plays it");
  });

  it("R1584000 the words are looked up when called, so a language change reaches a stat already made", async () => {
    const [first] = showcaseStats(tally({ "core-001": { defeated: 5 } }), null, seeded(1));
    expect(first?.title()).toBe("Most toppled");
    await setLocale("zh-CN");
    expect(first?.title()).toBe("最常击倒");
    expect(first?.line()).toBe("被击败 5 次");
  });
});

const TOKENS = ["core-t-sheep", "core-t-rush", "core-051-1"] as const;

/** Data for every one of the 65 stats, none of it on a token. */
const RICH = tally(
  {
    "core-001": {
      seen: 34,
      played: 12,
      playedAgainst: 9,
      destroyed: 8,
      defeated: 9,
      allured: 2,
      lethal: 3,
      survived: 5,
      damageDealt: 312,
      biggestHit: 14,
      overkill: 9,
      attacks: 41,
      healing: 96,
      drawn: 19,
      radiant: 6,
      playedInWin: 9,
      playedInLoss: 3,
      // R2649000's counters.
      tempExpired: 2,
      tempPlayed: 4,
      crumbled: 3,
      crumbledAgainst: 2,
      fengShuiGood: 2,
      fengShuiBad: 1,
      traded: 3,
      tradeDrawn: 3,
      created: 5,
      kills: 11,
      biggestKill: 9,
      reborn: 2,
      shieldsLost: 4,
      armorAbsorbed: 13,
      damageTaken: 40,
      doubleAttacks: 3,
      lifesteal: 18,
      sacrificed: 2,
      froze: 4,
      frozen: 3,
      thawed: 2,
      shattered: 1,
      flashback: 2,
      manaSaved: 17,
      countered: 2,
      counterspells: 3,
      burned: 1,
      bounced: 2,
      launched: 1,
    },
    "core-002": { seen: 20, played: 7, playedAgainst: 11, defeated: 2 },
    "core-003": { seen: 5, playedAgainst: 12 },
    "core-004": { seen: 2, played: 1 },
    "core-041": { seen: 9, played: 7, sprung: 6, playedInWin: 2, playedInLoss: 5 },
  },
  50,
  { bestStreak: 6, longestGame: 23, longestGamePlayed: { "core-002": 3 } },
);

/** R711000: RICH with every count in the thousands; the longest game's turns stay small, a turn number not an amount. */
const THOUSANDFOLD = 1000;
const RICH_IN_THOUSANDS: PlayerStats = {
  ...RICH,
  games: RICH.games * THOUSANDFOLD,
  wins: RICH.wins * THOUSANDFOLD,
  losses: RICH.losses * THOUSANDFOLD,
  draws: RICH.draws * THOUSANDFOLD,
  bestStreak: RICH.bestStreak * THOUSANDFOLD,
  cards: Object.fromEntries(
    Object.entries(RICH.cards).map(([id, counts]) => [
      id,
      Object.fromEntries(Object.entries(counts).map(([name, n]) => [name, n * THOUSANDFOLD])) as unknown as CardCounters,
    ]),
  ),
};

/** RICH, plus three tokens topping every counter a stat reads (one never destroyed, one always, one never played) and one in the longest game. */
const WITH_TOKENS: PlayerStats = {
  ...RICH,
  cards: {
    ...RICH.cards,
    [TOKENS[0]]: {
      ...NO_COUNTS,
      seen: 999,
      played: 999,
      playedAgainst: 999,
      defeated: 999,
      allured: 999,
      lethal: 999,
      sprung: 999,
      survived: 999,
      damageDealt: 999,
      biggestHit: 999,
      overkill: 999,
      attacks: 999,
      healing: 999,
      drawn: 999,
      radiant: 999,
      playedInWin: 999,
      // R2649000's counters, a drawn-but-unplayed brick among them.
      tempPlayed: 999,
      crumbled: 999,
      crumbledAgainst: 999,
      fengShuiGood: 999,
      fengShuiBad: 999,
      traded: 999,
      tradeDrawn: 999,
      created: 999,
      kills: 999,
      biggestKill: 999,
      reborn: 999,
      shieldsLost: 999,
      armorAbsorbed: 999,
      damageTaken: 999,
      doubleAttacks: 999,
      lifesteal: 999,
      sacrificed: 999,
      froze: 999,
      frozen: 999,
      thawed: 999,
      shattered: 999,
      flashback: 999,
      manaSaved: 999,
      countered: 999,
      counterspells: 999,
      burned: 999,
      bounced: 999,
      launched: 999,
    },
    [TOKENS[1]]: { ...NO_COUNTS, seen: 999, played: 999, playedAgainst: 999, destroyed: 999, defeated: 999, sprung: 999, survived: 999, playedInLoss: 999 },
    [TOKENS[2]]: { ...NO_COUNTS, seen: 999, playedAgainst: 999, drawn: 999, tempExpired: 999 },
  },
  longestGamePlayed: { [TOKENS[0]]: 9, "core-002": 3 },
};

const seen = (stats: ShowcaseStat[]): [string, string, string][] => stats.map((stat) => [stat.key, stat.cardId, stat.line()]);

function statOf(stats: PlayerStats, key: ShowcaseKey, seed = 1): ShowcaseStat | undefined {
  return showcaseStats(stats, null, seeded(seed)).find((stat) => stat.key === key);
}

describe("R1743000 a token is never a stat's card", () => {
  it("R1743000 the catalog's tokens are tokens, and the test tally's others are not", () => {
    for (const id of TOKENS) expect(CATALOG[id]?.token).toBe(true);
    for (const id of Object.keys(RICH.cards)) expect(CATALOG[id]?.token).toBe(false);
  });

  it("R1743000 a token topping every counter names no stat: each falls through to the top non-token card, and a pick on it is dropped", () => {
    const tokenPick: PocketPick = { id: TOKENS[0], playerRate: 0.9, baseRate: 0.1 };
    const stats = showcaseStats(WITH_TOKENS, tokenPick, seeded(4));
    const without = showcaseStats(RICH, null, seeded(4));
    expect(seen(stats)).toEqual(seen(without));
    expect(stats.map((stat) => stat.key)).toEqual(SHOWCASE_KEYS.filter((key) => key !== "pocketPick"));
    for (const stat of stats) expect(CATALOG[stat.cardId]?.token).toBe(false);
    for (const key of ["faithful", "fallen", "survivor", "record", "toppled", "lastLaugh", "workhorse"] as const) {
      expect(statOf(WITH_TOKENS, key)?.cardId).toBe("core-001");
    }
    expect(pocketStat(WITH_TOKENS, tokenPick)).toEqual([]);
    expect(showcaseStats(WITH_TOKENS, tokenPick, seeded(4)).some((stat) => stat.key === "pocketPick")).toBe(false);
    expect(pocketStat(WITH_TOKENS, PICK).map((stat) => [stat.key, stat.cardId])).toEqual([["pocketPick", "core-005"]]);
    expect(pocketStat(EMPTY_STATS, PICK)).toEqual([]);
    expect(pocketStat(WITH_TOKENS, null)).toEqual([]);
  });

  it("R1743000 a tally of nothing but tokens shows no stat but never throws", () => {
    const only = tally({ [TOKENS[0]]: { seen: 5, played: 5, damageDealt: 9, playedInWin: 6, drawn: 1 }, [TOKENS[1]]: { played: 1 } }, 12, {
      bestStreak: 3,
      longestGame: 9,
      longestGamePlayed: { [TOKENS[0]]: 2 },
    });
    expect(showcaseStats(only, null, seeded(1))).toEqual([]);
  });
});

describe("R1743000 the new stats", () => {
  it("R1743000 R2649000 all 65 keys show given data, in the order of SHOWCASE_KEYS, each with a title and an animation", () => {
    expect(SHOWCASE_KEYS).toHaveLength(65);
    expect(new Set(SHOWCASE_KEYS).size).toBe(65);
    const stats = showcaseStats(RICH, PICK, seeded(2));
    expect(stats.map((stat) => stat.key)).toEqual([...SHOWCASE_KEYS]);
    expect(stats.slice(10, 35).map((stat) => stat.title())).toEqual([
      "Glass cannon",
      "Unbreakable",
      "Grudge match",
      "Never tried it",
      "Easy target",
      "The closer",
      "Hair Trigger",
      "Ride or die",
      "Familiar face",
      "One-hit wonder",
      "Second fiddle",
      "Bronze medal",
      "Explorer",
      "Collector",
      "Workhorse",
      "Heavy hitter",
      "Overkill",
      "Brawler",
      "Medic",
      "Card shark",
      "Shine on",
      "Lucky charm",
      "Jinx",
      "Hot streak",
      "Marathon",
    ]);
    expect(stats.slice(10, 35).map((stat) => [stat.animation, stat.side])).toEqual([
      ["death", "you"], // Glass Cannon
      ["shield", "you"], // Unbreakable
      ["lunge", "you"], // Grudge Match
      ["lunge", "opponent"], // Never Tried It
      ["death", "opponent"], // Easy Target
      ["lunge", "you"], // The Closer
      ["trap", "you"], // Hair Trigger
      ["shield", "you"], // Ride or Die
      ["radiant", "you"], // Familiar Face
      ["entrance", "you"], // One-Hit Wonder
      ["entrance", "you"], // Second Fiddle
      ["entrance", "you"], // Bronze Medal
      ["entrance", "you"], // Explorer
      ["radiant", "you"], // Collector
      ["lunge", "you"], // Workhorse
      ["lunge", "you"], // Heavy Hitter
      ["lunge", "you"], // Overkill
      ["lunge", "you"], // Brawler
      ["shield", "you"], // Medic
      ["entrance", "you"], // Card Shark
      ["radiant", "you"], // Shine On
      ["radiant", "you"], // Lucky Charm
      ["death", "you"], // Jinx
      ["radiant", "you"], // Hot Streak
      ["entrance", "you"], // Marathon
    ]);
    expect(stats.slice(35).map((stat) => stat.title())).toEqual([
      "Use it or lose it",
      "Just in time",
      "Sand castle",
      "Outlasted",
      "Good Feng Shui",
      "Bad Feng Shui",
      "Hot potato",
      "Trade-in value",
      "Mass produced",
      "Executioner",
      "Giant slayer",
      "Second Wind",
      "Bubble wrap",
      "Iron wall",
      "Punching bag",
      "Double tap",
      "Vampire",
      "Martyr",
      "Cold snap",
      "Brain Freeze",
      "Spring thaw",
      "Shatter",
      "Encore",
      "Bargain hunter",
      "Denied",
      "Nope",
      "Burnt toast",
      "Frequent flyer",
      "Liftoff",
      "Brick",
    ]);
    expect(stats.slice(35).map((stat) => [stat.animation, stat.side])).toEqual([
      ["expire", "you"], // Use It or Lose It
      ["inTime", "you"], // Just in Time
      ["crumble", "you"], // Sand Castle
      ["crumble", "opponent"], // Outlasted
      ["radiant", "you"], // Good Feng Shui
      ["hit", "you"], // Bad Feng Shui
      ["bounce", "you"], // Hot Potato
      ["entrance", "you"], // Trade-In Value
      ["stamp", "you"], // Mass Produced
      ["lunge", "you"], // Executioner
      ["lunge", "you"], // Giant Slayer
      ["reborn", "you"], // Second Wind
      ["shield", "you"], // Bubble Wrap
      ["armor", "you"], // Iron Wall
      ["hit", "you"], // Punching Bag
      ["windfury", "you"], // Double Tap
      ["heal", "you"], // Vampire
      ["doom", "you"], // Martyr
      ["lunge", "you"], // Cold Snap
      ["freeze", "you"], // Brain Freeze
      ["thaw", "you"], // Spring Thaw
      ["lunge", "you"], // Shatter
      ["reborn", "you"], // Encore
      ["radiant", "you"], // Bargain Hunter
      ["exile", "you"], // Denied
      ["trap", "you"], // Nope, on a Unit
      ["death", "you"], // Burnt Toast
      ["bounce", "you"], // Frequent Flyer
      ["launch", "you"], // Liftoff
      ["exile", "you"], // Brick
    ]);
  });

  it("R1743000 R2648000 a tally with only a seen card shows Familiar Face and Collector, and a new total alone shows its stat", () => {
    expect(keys(tally({ "core-001": { seen: 1 } }))).toEqual(["familiarFace", "collector"]);
    expect(keys(tally({ "core-001": { seen: 1 } }, 12, { bestStreak: 2 }))).toEqual(["familiarFace", "collector"]);
    expect(keys(tally({ "core-001": { played: 3, playedInWin: 1 } }, 12, { bestStreak: 2, longestGame: 4 }))).toEqual([
      "faithful",
      "record",
      "explorer",
      "hotStreak",
      "marathon",
    ]);
  });

  it("R1743000 Glass Cannon is the card destroyed most per play of at least SHOWCASE_MIN_PLAYS, a tie to the lower id", () => {
    const base = { "core-009": { played: 10, destroyed: 8 }, "core-003": { played: 10, destroyed: 8 }, "core-002": { played: SHOWCASE_MIN_PLAYS - 1, destroyed: SHOWCASE_MIN_PLAYS - 1 } };
    const found = statOf(tally(base), "glassCannon");
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "destroyed 8 of the 10 times you played it"]);
    // A better share beats a bigger sample, and a count past the plays is capped at them.
    expect(statOf(tally({ ...base, "core-007": { played: SHOWCASE_MIN_PLAYS, destroyed: SHOWCASE_MIN_PLAYS } }), "glassCannon")?.cardId).toBe("core-007");
    expect(statOf(tally({ "core-001": { played: 5, destroyed: 9 } }), "glassCannon")?.line()).toBe("destroyed 5 of the 5 times you played it");
    expect(statOf(tally({ "core-002": base["core-002"] }), "glassCannon")).toBeUndefined();
    expect(statOf(tally({ "core-001": { played: 10 }, "core-002": { destroyed: 4 } }), "glassCannon")).toBeUndefined();
  });

  it("R1743000 Unbreakable is the most played card that was never destroyed", () => {
    const found = statOf(tally({ "core-009": { played: 12 }, "core-003": { played: 12 }, "core-004": { played: 20, destroyed: 1 } }), "unbreakable");
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "played 12×, never destroyed"]);
    expect(statOf(tally({ "core-004": { played: 3, destroyed: 1 }, "core-005": { seen: 4 } }), "unbreakable")).toBeUndefined();
  });

  it("R1743000 Grudge Match is the card with the most of the lesser of the plays by you and by them", () => {
    const found = statOf(
      tally({ "core-009": { played: 7, playedAgainst: 9 }, "core-003": { played: 7, playedAgainst: 12 }, "core-004": { played: 20, playedAgainst: 2 } }),
      "grudgeMatch",
    );
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "you 7×, them 12×"]);
    expect(statOf(tally({ "core-001": { played: 4 }, "core-002": { playedAgainst: 6 } }), "grudgeMatch")).toBeUndefined();
  });

  it("R1743000 Never Tried It is the card faced most that you never played, on the opponent's side", () => {
    const found = statOf(
      tally({ "core-009": { playedAgainst: 11 }, "core-003": { playedAgainst: 11 }, "core-004": { playedAgainst: 30, played: 1 } }),
      "neverTried",
    );
    expect([found?.cardId, found?.line(), found?.side]).toEqual(["core-003", "faced 11×, never played it yourself", "opponent"]);
    expect(statOf(tally({ "core-004": { playedAgainst: 30, played: 1 }, "core-005": { played: 3 } }), "neverTried")).toBeUndefined();
  });

  it("R1743000 Easy Target is the card taken down most per time you faced it, at least SHOWCASE_MIN_PLAYS", () => {
    const base = { "core-009": { playedAgainst: 10, defeated: 9 }, "core-003": { playedAgainst: 10, defeated: 9 }, "core-004": { playedAgainst: SHOWCASE_MIN_PLAYS - 1, defeated: SHOWCASE_MIN_PLAYS - 1 } };
    const found = statOf(tally(base), "easyTarget");
    expect([found?.cardId, found?.line(), found?.side]).toEqual(["core-003", "taken down 9 of the 10 times you faced it", "opponent"]);
    expect(statOf(tally({ "core-004": base["core-004"] }), "easyTarget")).toBeUndefined();
    expect(statOf(tally({ "core-004": { playedAgainst: 12 } }), "easyTarget")).toBeUndefined();
  });

  it("R1743000 The Closer is the card with the most winning blows per play, at least SHOWCASE_MIN_PLAYS", () => {
    const base = { "core-009": { played: 5, lethal: 3 }, "core-003": { played: 5, lethal: 3 }, "core-004": { played: SHOWCASE_MIN_PLAYS - 1, lethal: SHOWCASE_MIN_PLAYS - 1 } };
    const found = statOf(tally(base), "closer");
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "the winning blow in 3 of 5 plays"]);
    expect(statOf(tally({ "core-004": base["core-004"] }), "closer")).toBeUndefined();
    expect(statOf(tally({ "core-004": { played: 9 } }), "closer")).toBeUndefined();
  });

  it("R1743000 Hair Trigger is the Trap that sprang most per play, at least SHOWCASE_MIN_PLAYS", () => {
    const base = { "core-060": { played: 7, sprung: 6 }, "core-041": { played: 7, sprung: 6 }, "core-085": { played: SHOWCASE_MIN_PLAYS - 1, sprung: SHOWCASE_MIN_PLAYS - 1 } };
    const found = statOf(tally(base), "hairTrigger");
    expect([found?.cardId, found?.line(), found?.animation]).toEqual(["core-041", "sprung 6 of the 7 times you set it", "trap"]);
    expect(statOf(tally({ "core-085": base["core-085"] }), "hairTrigger")).toBeUndefined();
    expect(statOf(tally({ "core-041": { played: 7 } }), "hairTrigger")).toBeUndefined();
  });

  it("R1743000 R2648000 Ride or Die is the card still standing most per win it was played in, at least SHOWCASE_MIN_PLAYS", () => {
    const base = {
      "core-009": { playedInWin: 6, survived: 5 },
      "core-003": { playedInWin: 6, survived: 5 },
      "core-004": { playedInWin: SHOWCASE_MIN_PLAYS - 1, survived: SHOWCASE_MIN_PLAYS - 1 },
    };
    const found = statOf(tally(base), "rideOrDie");
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "still standing at the end of 5 of the 6 wins you played it in"]);
    expect(statOf(tally({ "core-004": base["core-004"] }), "rideOrDie")).toBeUndefined();
    expect(statOf(tally({ "core-004": { playedInWin: 9 } }), "rideOrDie")).toBeUndefined();
    // Survived only counts in a won game, so plays alone name no card.
    expect(statOf(tally({ "core-004": { played: 6, survived: 5 } }), "rideOrDie")).toBeUndefined();
  });

  it("R1743000 Familiar Face is the card seen in most games, worded with the games, and singular for one", () => {
    const found = statOf(tally({ "core-009": { seen: 34 }, "core-003": { seen: 34 }, "core-004": { seen: 2 } }, 50), "familiarFace");
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "in 34 of your 50 games"]);
    expect(statOf(tally({ "core-004": { seen: 1 } }, 1), "familiarFace")?.line()).toBe("in 1 of your 1 game");
    expect(statOf(tally({ "core-004": { played: 1 } }), "familiarFace")).toBeUndefined();
  });

  it("R1743000 One-Hit Wonder is a card played exactly once, drawn with the showcase's random source, and no draw with none", () => {
    const stats = tally({ "core-009": { played: 1 }, "core-003": { played: 1 }, "core-004": { played: 2 }, "core-006": { playedAgainst: 1 }, [TOKENS[0]]: { played: 1 } });
    for (const seed of [1, 2, 3, 4, 5, 6]) {
      const mirror = seeded(seed);
      const ids = ["core-003", "core-009"];
      const found = statOf(stats, "oneHitWonder", seed);
      expect([found?.cardId, found?.line()]).toEqual([ids[Math.floor(mirror() * ids.length)], "played once. Just once."]);
    }
    expect(new Set([1, 2, 3, 4, 5, 6, 7, 8].map((seed) => statOf(stats, "oneHitWonder", seed)?.cardId))).toEqual(new Set(["core-003", "core-009"]));
    expect(statOf(tally({ "core-004": { played: 2 }, [TOKENS[0]]: { played: 1 } }), "oneHitWonder")).toBeUndefined();
  });

  it("R1743000 Second Fiddle and Bronze Medal are the #2 and #3 most played cards, a tie to the lower id, a token passed over", () => {
    const stats = tally({
      "core-009": { played: 12 },
      "core-004": { played: 7 },
      "core-003": { played: 7 },
      "core-005": { played: 5 },
      [TOKENS[0]]: { played: 50 },
    });
    const second = statOf(stats, "secondFiddle");
    const third = statOf(stats, "bronzeMedal");
    expect([second?.cardId, second?.line()]).toEqual(["core-003", "your #2, played 7×"]);
    expect([third?.cardId, third?.line()]).toEqual(["core-004", "your #3, played 7×"]);
    expect(statOf(tally({ "core-009": { played: 12 } }), "secondFiddle")).toBeUndefined();
    expect(statOf(tally({ "core-009": { played: 12 }, "core-003": { played: 7 } }), "bronzeMedal")).toBeUndefined();
    expect(statOf(tally({ "core-009": { played: 12 }, "core-003": { played: 7 } }), "secondFiddle")?.cardId).toBe("core-003");
    expect(statOf(tally({ "core-009": { played: 12 }, [TOKENS[0]]: { played: 7 } }), "secondFiddle")).toBeUndefined();
  });

  it("R1743000 Explorer is a card played, drawn with the random source, worded with how many different cards were played", () => {
    const stats = tally({ "core-001": { played: 2 }, "core-002": { played: 1 }, "core-003": { seen: 4 }, [TOKENS[0]]: { played: 3 } });
    for (const seed of [1, 2, 3, 4, 5, 6]) {
      const mirror = seeded(seed);
      mirror(); // One-Hit Wonder's draw: core-002 was played exactly once.
      const ids = ["core-001", "core-002"];
      const found = statOf(stats, "explorer", seed);
      expect([found?.cardId, found?.line()]).toEqual([ids[Math.floor(mirror() * ids.length)], "2 different cards played"]);
    }
    expect(statOf(tally({ "core-001": { played: 3 } }), "explorer")?.line()).toBe("1 different card played");
    expect(statOf(tally({ "core-001": { seen: 3 }, [TOKENS[0]]: { played: 3 } }), "explorer")).toBeUndefined();
  });

  it("R1743000 Collector is a card seen from the shipped sets, drawn with the random source, worded out of their non-token cards", () => {
    const stats = tally({ "core-001": { seen: 2 }, "core-002": { seen: 1 }, "core-003": { played: 4 }, "gone-001": { seen: 3 }, [TOKENS[0]]: { seen: 5 } });
    for (const seed of [1, 2, 3, 4, 5, 6]) {
      const mirror = seeded(seed);
      mirror(); // Explorer's draw: core-003 is the one card played.
      const ids = ["core-001", "core-002"];
      const found = statOf(stats, "collector", seed);
      expect([found?.cardId, found?.line()]).toEqual([ids[Math.floor(mirror() * ids.length)], `seen 2 of ${formatNumber(shippedPool().length)} cards`]);
    }
    expect(shippedPool().every((def) => !def.token)).toBe(true);
    expect(statOf(tally({ [TOKENS[0]]: { seen: 5 }, "gone-001": { seen: 3 } }), "collector")).toBeUndefined();
  });

  it("R1743000 the random stats draw once each and only with a candidate, in the order One-Hit Wonder, Explorer, Collector", () => {
    const counting = (): { random: RandomSource; calls: () => number } => {
      const inner = seeded(9);
      let n = 0;
      return {
        random: () => {
          n += 1;
          return inner();
        },
        calls: () => n,
      };
    };
    const none = counting();
    showcaseStats(tally({ "core-001": { defeated: 4 } }), null, none.random);
    expect(none.calls()).toBe(0);
    const some = counting();
    showcaseStats(tally({ "core-001": { played: 2, seen: 3 } }), null, some.random);
    expect(some.calls()).toBe(2);
    const all = counting();
    showcaseStats(tally({ "core-001": { played: 1, seen: 3 } }), null, all.random);
    expect(all.calls()).toBe(3);
    expect(seen(showcaseStats(RICH, null, seeded(5)))).toEqual(seen(showcaseStats(RICH, null, seeded(5))));
  });

  it.each([
    ["workhorse", "damageDealt", 312, "dealt 312 damage"],
    ["heavyHitter", "biggestHit", 14, "hit for 14 once"],
    ["overkill", "overkill", 9, "hit 9 harder than it needed to"],
    ["brawler", "attacks", 41, "attacked 41×"],
    ["medic", "healing", 96, "healed 96"],
    ["cardShark", "drawn", 19, "drawn 19×"],
    ["shineOn", "radiant", 6, "made Radiant 6×"],
  ] as const)("R1743000 %s is the card with the most %s, a tie to the lower id, and left out with none", (key, counter, n, line) => {
    const found = statOf(tally({ "core-009": { [counter]: n }, "core-003": { [counter]: n }, "core-004": { [counter]: n - 1 } }), key);
    expect([found?.cardId, found?.line()]).toEqual(["core-003", line]);
    expect(statOf(tally({ "core-004": { seen: 2, played: 3 } }), key)).toBeUndefined();
    expect(statOf(tally({ [TOKENS[0]]: { [counter]: n } }), key)).toBeUndefined();
  });

  it("R1743000 R2648000 Lucky Charm and Jinx are the highest win and loss shares of the games a card was played in, at least SHOWCASE_MIN_PLAYS", () => {
    const base = {
      "core-009": { playedInWin: 9, playedInLoss: 2 },
      "core-003": { playedInWin: 9, playedInLoss: 2 },
      "core-004": { playedInWin: SHOWCASE_MIN_PLAYS - 1 },
      "core-005": { playedInWin: 2, playedInLoss: 7 },
      "core-006": { playedInWin: 2, playedInLoss: 7 },
      "core-007": { playedInLoss: SHOWCASE_MIN_PLAYS - 1 },
    };
    const comeback = statOf(tally(base), "luckyCharm");
    const jinx = statOf(tally(base), "jinx");
    expect([comeback?.cardId, comeback?.line()]).toEqual(["core-003", "won 9 of the 11 games you played it in"]);
    expect([jinx?.cardId, jinx?.line()]).toEqual(["core-005", "lost 7 of the 9 games you played it in"]);
    expect([comeback?.animation, jinx?.animation]).toEqual(["radiant", "death"]);
    // Under the floor, or with nothing won (or lost): left out.
    expect(statOf(tally({ "core-004": base["core-004"], "core-007": base["core-007"] }), "luckyCharm")).toBeUndefined();
    expect(statOf(tally({ "core-004": base["core-004"], "core-007": base["core-007"] }), "jinx")).toBeUndefined();
    expect(statOf(tally({ "core-001": { playedInLoss: 8 } }), "luckyCharm")).toBeUndefined();
    expect(statOf(tally({ "core-001": { playedInWin: 8 } }), "jinx")).toBeUndefined();
  });

  it("R1743000 R2648000 Hot Streak is the card played in the most wins and the best streak, singular for one win, left out with no streak or no card", () => {
    const found = statOf(tally({ "core-009": { playedInWin: 4 }, "core-003": { playedInWin: 4 } }, 12, { bestStreak: 6 }), "hotStreak");
    expect([found?.cardId, found?.line()]).toEqual(["core-003", "best streak: 6 wins"]);
    expect(statOf(tally({ "core-003": { playedInWin: 4 } }, 12, { bestStreak: 1 }), "hotStreak")?.line()).toBe("best streak: 1 win");
    expect(statOf(tally({ "core-003": { played: 4 } }, 12, { streak: 3 }), "hotStreak")).toBeUndefined();
    expect(statOf(tally({ "core-003": { seen: 4 } }, 12, { bestStreak: 6 }), "hotStreak")).toBeUndefined();
  });

  it("R1743000 Marathon is the most played card of the longest game, else the most played overall, and the turns", () => {
    const longest = { longestGame: 23, longestGamePlayed: { "core-009": 4, "core-003": 4, "core-002": 1 } };
    const base = { "core-005": { played: 30 }, "core-009": { played: 8 } };
    const found = statOf(tally(base, 12, longest), "marathon");
    expect([found?.cardId, found?.line(), found?.animation]).toEqual(["core-003", "longest game: 23 turns", "entrance"]);
    // No plays in that game: the card played most overall. A token in it is passed over.
    expect(statOf(tally(base, 12, { longestGame: 23 }), "marathon")?.cardId).toBe("core-005");
    expect(statOf(tally(base, 12, { longestGame: 23, longestGamePlayed: { [TOKENS[0]]: 9 } }), "marathon")?.cardId).toBe("core-005");
    expect(statOf(tally(base, 12, { longestGame: 23, longestGamePlayed: { [TOKENS[0]]: 9, "core-002": 1 } }), "marathon")?.cardId).toBe("core-002");
    expect(statOf(tally(base, 12, { longestGame: 1 }), "marathon")?.line()).toBe("longest game: 1 turn");
    expect(statOf(tally(base, 12, { longestGamePlayed: { "core-002": 1 } }), "marathon")).toBeUndefined();
    expect(statOf(tally({ "core-005": { seen: 3 } }, 12, { longestGame: 9 }), "marathon")).toBeUndefined();
  });

  it("R1743000 the new stats' words are looked up when called, in Chinese too", async () => {
    const found = statOf(RICH, "glassCannon");
    expect(found?.title()).toBe("Glass cannon");
    await setLocale("zh-CN");
    expect(found?.title()).toBe("玻璃大炮");
    expect(found?.line()).toBe("打出 12 次，被摧毁 8 次");
  });
});

describe("R2648000 a stat names the right kind of card", () => {
  it("R2648000 Unbreakable passes over a Spell, a Trap, an Indestructible Unit and a Unit under the floor", () => {
    const base = {
      "core-005": { played: 30 }, // a Spell
      "core-041": { played: 25 }, // a Trap
      "core-066": { played: 20 }, // a Unit that prints Indestructible
      "classic-033": { played: 15 }, // a Unit that prints Indestructible on its Radiant face
      "core-001": { played: SHOWCASE_MIN_PLAYS - 1 }, // a Unit under the floor
    };
    expect(statOf(tally(base), "unbreakable")).toBeUndefined();
    const found = statOf(tally({ ...base, "core-002": { played: SHOWCASE_MIN_PLAYS } }), "unbreakable");
    expect([found?.cardId, found?.line()]).toEqual(["core-002", `played ${String(SHOWCASE_MIN_PLAYS)}×, never destroyed`]);
  });

  it("R2648000 Glass Cannon and Workhorse pass over a Spell", () => {
    const spell = { "core-005": { played: 10, destroyed: 9, damageDealt: 50 } };
    for (const key of ["glassCannon", "workhorse"] as const) expect(statOf(tally(spell), key)).toBeUndefined();
    const both = tally({ ...spell, "core-001": { played: 10, destroyed: 2, damageDealt: 3 } });
    const cannon = statOf(both, "glassCannon");
    const horse = statOf(both, "workhorse");
    expect([cannon?.cardId, cannon?.line()]).toEqual(["core-001", "destroyed 2 of the 10 times you played it"]);
    expect([horse?.cardId, horse?.line()]).toEqual(["core-001", "dealt 3 damage"]);
  });

  it("R2648000 Hot Streak's card differs from Old Faithful's when the most-played card is not the one with the most wins", () => {
    const stats = tally({ "core-001": { played: 9, playedInWin: 1 }, "core-002": { played: 3, playedInWin: 3 } }, 12, { bestStreak: 2 });
    expect(statOf(stats, "faithful")?.cardId).toBe("core-001");
    const hot = statOf(stats, "hotStreak");
    expect([hot?.cardId, hot?.line()]).toEqual(["core-002", "best streak: 2 wins"]);
  });

  it("R2648000 The Record and Familiar Face can differ", () => {
    const stats = tally({ "core-001": { seen: 30, playedInWin: 1 }, "core-002": { seen: 4, playedInWin: 3, playedInLoss: 2 } });
    const record = statOf(stats, "record");
    expect([record?.cardId, record?.line()]).toEqual(["core-002", "12 games: 7 won, 4 lost, 1 drawn (58% won)"]);
    expect(statOf(stats, "familiarFace")?.cardId).toBe("core-001");
    // No game with a card played in names no card for the record.
    expect(statOf(tally({ "core-001": { seen: 30, played: 3 } }), "record")).toBeUndefined();
  });

  it("R2648000 Survivor's line says a win", () => {
    expect(statOf(tally({ "core-001": { survived: 7 } }), "survivor")?.line()).toBe("standing at the end of a win 7×");
  });

  it("R2648000 Lucky Charm keeps Comeback Kid's card", () => {
    expect(SHOWCASE_KEYS).toContain("luckyCharm");
    expect(SHOWCASE_KEYS as readonly string[]).not.toContain("comebackKid");
    const found = statOf(RICH, "luckyCharm");
    expect([found?.title(), found?.cardId, found?.line()]).toEqual(["Lucky charm", "core-001", "won 9 of the 12 games you played it in"]);
  });

  it.each([
    ["a Spell", "cast", "core-005", "core-021"],
    ["a Field Spell", "cast", "core-006", "core-040"],
    ["a Trap", "trap", "core-041", "core-060"],
    ["a Field Trap", "trap", "core-018", "core-071"],
    ["a Unit", "lunge", "core-001", "core-002"],
    ["an Animated card", "lunge", "classic-038", "classic-005"],
  ] as const)("R2648000 every lunge stat on %s plays %s", (_what, animation, a, b) => {
    const stats = tally({
      [a]: { played: 6, playedAgainst: 9, lethal: 6, biggestHit: 4, overkill: 2, attacks: 3 },
      [b]: { playedAgainst: 12 },
    });
    const lunges = ["nemesis", "lastLaugh", "grudgeMatch", "neverTried", "closer", "heavyHitter", "overkill", "brawler"] as const;
    for (const key of lunges) {
      const found = statOf(stats, key);
      expect(found, key).toBeDefined();
      expect([key, found?.animation]).toEqual([key, animation]);
    }
  });

  it("R2648000 animationFor changes only a lunge", () => {
    expect(animationFor("core-005", "death")).toBe("death");
    expect(animationFor("core-041", "radiant")).toBe("radiant");
    expect(animationFor("gone-001", "lunge")).toBe("lunge");
    expect(animationFor("core-005", "lunge")).toBe("cast");
    expect(animationFor("core-041", "lunge")).toBe("trap");
    expect(animationFor("core-001", "lunge")).toBe("lunge");
  });
});

describe("R2649000 the game's own mechanics", () => {
  type Row = readonly [ShowcaseKey, CardCounter, string, number, (n: number) => string, StageAnimation, "you" | "opponent"];
  /** Each stat that names the card with the most of one counter: its title, a count, its line for any count, its animation and its side. */
  const ROWS: readonly Row[] = [
    ["useItOrLoseIt", "tempExpired", "Use it or lose it", 4, (n) => `slipped away unplayed ${String(n)}×`, "expire", "you"],
    ["sandCastle", "crumbled", "Sand castle", 3, (n) => `crumbled ${String(n)}×`, "crumble", "you"],
    ["outlasted", "crumbledAgainst", "Outlasted", 5, (n) => `waited it out ${String(n)}×`, "crumble", "opponent"],
    ["goodFengShui", "fengShuiGood", "Good Feng Shui", 2, (n) => `blessed by Feng Shui ${String(n)}×`, "radiant", "you"],
    ["badFengShui", "fengShuiBad", "Bad Feng Shui", 2, (n) => `cursed by Feng Shui ${String(n)}×`, "hit", "you"],
    ["hotPotato", "traded", "Hot potato", 6, (n) => `traded away ${String(n)}×`, "bounce", "you"],
    ["tradeInValue", "tradeDrawn", "Trade-in value", 6, (n) => `pulled from a trade ${String(n)}×`, "entrance", "you"],
    ["massProduced", "created", "Mass produced", 8, (n) => `created ${String(n)}×`, "stamp", "you"],
    ["executioner", "kills", "Executioner", 12, (n) => (n === 1 ? "took down 1 enemy" : `took down ${String(n)} enemies`), "lunge", "you"],
    ["giantSlayer", "biggestKill", "Giant slayer", 9, (n) => `felled a ${String(n)}-health giant`, "lunge", "you"],
    ["secondWind", "reborn", "Second Wind", 3, (n) => `rose again ${String(n)}×`, "reborn", "you"],
    ["bubbleWrap", "shieldsLost", "Bubble wrap", 7, (n) => `shield popped ${String(n)}×`, "shield", "you"],
    ["ironWall", "armorAbsorbed", "Iron wall", 21, (n) => `shrugged off ${String(n)} damage`, "armor", "you"],
    ["punchingBag", "damageTaken", "Punching bag", 44, (n) => `took ${String(n)} damage`, "hit", "you"],
    ["doubleTap", "doubleAttacks", "Double tap", 5, (n) => `attacked twice in a turn ${String(n)}×`, "windfury", "you"],
    ["vampire", "lifesteal", "Vampire", 17, (n) => `drained ${String(n)} health`, "heal", "you"],
    ["martyr", "sacrificed", "Martyr", 4, (n) => `gave itself up ${String(n)}×`, "doom", "you"],
    ["coldSnap", "froze", "Cold snap", 6, (n) => (n === 1 ? "froze 1 enemy" : `froze ${String(n)} enemies`), "lunge", "you"],
    ["brainFreeze", "frozen", "Brain Freeze", 5, (n) => `frozen ${String(n)}×`, "freeze", "you"],
    ["springThaw", "thawed", "Spring thaw", 4, (n) => `thawed out ${String(n)}×`, "thaw", "you"],
    ["shatter", "shattered", "Shatter", 3, (n) => (n === 1 ? "shattered 1 frozen enemy" : `shattered ${String(n)} frozen enemies`), "lunge", "you"],
    ["encore", "flashback", "Encore", 2, (n) => `played from the graveyard ${String(n)}×`, "reborn", "you"],
    ["bargainHunter", "manaSaved", "Bargain hunter", 15, (n) => `saved ${String(n)} mana`, "radiant", "you"],
    ["denied", "countered", "Denied", 3, (n) => `countered ${String(n)}×`, "exile", "you"],
    ["nope", "counterspells", "Nope", 4, (n) => (n === 1 ? "stopped 1 play cold" : `stopped ${String(n)} plays cold`), "trap", "you"],
    ["burntToast", "burned", "Burnt toast", 2, (n) => `burned from a full hand ${String(n)}×`, "death", "you"],
    ["frequentFlyer", "bounced", "Frequent flyer", 5, (n) => `bounced back to hand ${String(n)}×`, "bounce", "you"],
    ["liftoff", "launched", "Liftoff", 3, (n) => (n === 1 ? "flew in 1 launched Starship" : `flew in ${String(n)} launched Starships`), "launch", "you"],
  ];

  it.each(ROWS)(
    "R2649000 %s is the card with the most %s, a tie to the lower id, worded for any count, left out with none, a token passed over",
    (key, counter, title, n, line, animation, side) => {
      // core-009 and core-003 are Units, so a lunge stays a lunge and Nope plays the Trap's reveal.
      const found = statOf(tally({ "core-009": { [counter]: n }, "core-003": { [counter]: n }, "core-004": { [counter]: n - 1 } }), key);
      expect([found?.cardId, found?.title(), found?.line(), found?.animation, found?.side]).toEqual(["core-003", title, line(n), animation, side]);
      // The singular, where the line has a word to bend.
      expect(statOf(tally({ "core-003": { [counter]: 1 } }), key)?.line()).toBe(line(1));
      // No data, and a token topping it, which gives way to the next card.
      expect(statOf(tally({ "core-004": { seen: 2, played: 3 } }), key)).toBeUndefined();
      expect(statOf(tally({ [TOKENS[0]]: { [counter]: n } }), key)).toBeUndefined();
      expect(statOf(tally({ [TOKENS[0]]: { [counter]: n + 9 }, "core-003": { [counter]: n } }), key)?.cardId).toBe("core-003");
    },
  );

  it("R2649000 Just in Time is the card played most per time it was Temporary, at least SHOWCASE_MIN_PLAYS, a tie to the lower id, a token passed over", () => {
    const base = {
      "core-009": { tempPlayed: 4, tempExpired: 1 },
      "core-003": { tempPlayed: 4, tempExpired: 1 },
      "core-004": { tempPlayed: SHOWCASE_MIN_PLAYS - 1 },
    };
    const found = statOf(tally(base), "justInTime");
    expect([found?.cardId, found?.title(), found?.line(), found?.animation, found?.side]).toEqual([
      "core-003",
      "Just in time",
      "played 4 of the 5 times it was Temporary",
      "inTime",
      "you",
    ]);
    expect(statOf(tally({ "core-003": { tempPlayed: 1, tempExpired: 4 } }), "justInTime")?.line()).toBe("played 1 of the 5 times it was Temporary");
    // Under the floor, never played in time, no data, or a token: left out or passed over.
    expect(statOf(tally({ "core-004": base["core-004"] }), "justInTime")).toBeUndefined();
    expect(statOf(tally({ "core-004": { tempExpired: 9 } }), "justInTime")).toBeUndefined();
    expect(statOf(tally({ "core-004": { played: 9 } }), "justInTime")).toBeUndefined();
    expect(statOf(tally({ ...base, [TOKENS[0]]: { tempPlayed: 9 } }), "justInTime")?.cardId).toBe("core-003");
  });

  it("R2649000 Mass Produced's most-created token gives way to the next card, the Coin among the tokens", () => {
    expect(CATALOG["core-t-coin"]?.token).toBe(true);
    const found = statOf(tally({ "core-t-sheep": { created: 30 }, "core-t-coin": { created: 20 }, "core-002": { created: 4 } }), "massProduced");
    expect([found?.cardId, found?.line()]).toEqual(["core-002", "created 4×"]);
    expect(statOf(tally({ "core-t-sheep": { created: 30 }, "core-t-coin": { created: 20 } }), "massProduced")).toBeUndefined();
  });

  it("R2649000 Nope casts on a Spell and is revealed on a Trap or any other card", () => {
    expect(statOf(tally({ "core-005": { counterspells: 2 } }), "nope")?.animation).toBe("cast");
    expect(statOf(tally({ "core-006": { counterspells: 2 } }), "nope")?.animation).toBe("cast");
    expect(statOf(tally({ "core-041": { counterspells: 2 } }), "nope")?.animation).toBe("trap");
    expect(statOf(tally({ "core-018": { counterspells: 2 } }), "nope")?.animation).toBe("trap");
    expect(statOf(tally({ "core-001": { counterspells: 2 } }), "nope")?.animation).toBe("trap");
  });

  it("R2649000 a lunge stat on a Spell casts and on a Trap is revealed", () => {
    for (const key of ["executioner", "giantSlayer", "coldSnap", "shatter"] as const) {
      const counter = ({ executioner: "kills", giantSlayer: "biggestKill", coldSnap: "froze", shatter: "shattered" } as const)[key];
      expect([key, statOf(tally({ "core-005": { [counter]: 2 } }), key)?.animation]).toEqual([key, "cast"]);
      expect([key, statOf(tally({ "core-041": { [counter]: 2 } }), key)?.animation]).toEqual([key, "trap"]);
    }
  });

  it("R2649000 Brick is the card drawn most more often than played, with at least SHOWCASE_MIN_PLAYS draws, a tie to the lower id, a token passed over", () => {
    const base = {
      "core-009": { drawn: 9, played: 2 },
      "core-003": { drawn: 9, played: 2 },
      "core-004": { drawn: SHOWCASE_MIN_PLAYS - 1 },
      "core-005": { drawn: 20, played: 19 },
    };
    const found = statOf(tally(base), "brick");
    expect([found?.cardId, found?.title(), found?.line(), found?.animation, found?.side]).toEqual(["core-003", "Brick", "drawn 9×, played 2×", "exile", "you"]);
    // Under the floor, played as often as drawn, no data, or a token: left out or passed over.
    expect(statOf(tally({ "core-004": base["core-004"] }), "brick")).toBeUndefined();
    expect(statOf(tally({ "core-004": { drawn: 7, played: 7 } }), "brick")).toBeUndefined();
    expect(statOf(tally({ "core-004": { played: 9 } }), "brick")).toBeUndefined();
    expect(statOf(tally({ ...base, [TOKENS[0]]: { drawn: 50 } }), "brick")?.cardId).toBe("core-003");
    expect(statOf(tally({ "core-004": { drawn: SHOWCASE_MIN_PLAYS, played: 4 } }), "brick")?.line()).toBe(`drawn ${String(SHOWCASE_MIN_PLAYS)}×, played 4×`);
  });

  it("R2649000 the new stats' words are looked up when called, in Chinese too", async () => {
    const one = statOf(tally({ "core-003": { kills: 1 } }), "executioner");
    const many = statOf(RICH, "executioner");
    expect([one?.line(), many?.line()]).toEqual(["took down 1 enemy", "took down 11 enemies"]);
    await setLocale("zh-CN");
    expect([many?.title(), many?.line(), one?.line()]).toEqual(["刽子手", "击败 11 个敌人", "击败 1 个敌人"]);
    expect(statOf(RICH, "brick")?.line()).toBe("被抽到 19 次，打出 12 次");
  });
});

describe("every showcase line groups its counts", () => {
  /** Every counter of one card at a count past 999. */
  const BIG = 12_345;
  const everyCounter = (over: Partial<CardCounters> = {}): CardCounters => ({
    ...NO_COUNTS,
    ...Object.fromEntries(CARD_COUNTERS.map((counter) => [counter, BIG])),
    ...over,
  });

  it("R1743000 a record at 12,345 games reads with its numbers grouped, and under 1,000 as before", () => {
    const big = tally({}, 12_345, { wins: 7000, losses: 5000, draws: 345 });
    expect(recordLine(big)).toBe(`${formatNumber(12_345)} games: ${formatNumber(7000)} won, ${formatNumber(5000)} lost, 345 drawn (57% won)`);
    expect(recordLine(tally({}))).toBe("12 games: 7 won, 4 lost, 1 drawn (58% won)");
  });

  it("R1743000 no line of any stat holds four digits in a row when every counter is 12,345", () => {
    // One card topping every counter; a second one played and never destroyed, a third faced and never played, two more for the played ranks.
    const stats = tally(
      {
        "core-001": everyCounter(),
        "core-002": everyCounter({ destroyed: 0, defeated: 0, playedAgainst: 0, played: BIG - 1 }),
        "core-003": everyCounter({ played: 0, drawn: 12_346 }),
        "core-004": { ...NO_COUNTS, played: BIG - 2 },
        "core-005": { ...NO_COUNTS, played: 1 },
      },
      BIG,
      { wins: BIG, losses: BIG, draws: BIG, bestStreak: BIG, longestGame: BIG, longestGamePlayed: { "core-001": BIG } },
    );
    const pick: PocketPick = { id: "core-001", playerRate: 0.9, baseRate: 0.0001 };
    const all = [...showcaseStats(stats, pick, seeded(1)), ...pocketStat(stats, pick)];
    expect(new Set(all.map((one) => one.key))).toEqual(new Set(SHOWCASE_KEYS));
    for (const one of all.filter((stat) => stat.key === "pocketPick")) expect(one.line()).toBe(`you play it ${formatNumber(9000)}× as often as everyone else`);
    for (const one of all) expect(one.line(), one.key).not.toMatch(/\d{4}/);
  });
});

describe("R1743000 the bag", () => {
  const A = SHOWCASE_KEYS.slice(0, 5);

  it("R1743000 a round is every key once, in the order the seed shuffles them, and each round again", () => {
    let bag: ShowcaseBag = EMPTY_BAG;
    const random = seeded(7);
    const mirror = seeded(7);
    const shown: ShowcaseKey[] = [];
    for (let i = 0; i < A.length * 4; i += 1) {
      bag = nextInBag(bag, A, random);
      expect(bag.shown).not.toBeNull();
      shown.push(bag.shown as ShowcaseKey);
    }
    for (let round = 0; round < 4; round += 1) {
      const one = shown.slice(round * A.length, (round + 1) * A.length);
      expect([...one].sort()).toEqual([...A].sort());
    }
    // The first round is the seed's own shuffle (a Fisher-Yates, as the fan's).
    const expected = [...A];
    for (let i = expected.length - 1; i > 0; i -= 1) {
      const j = Math.min(i, Math.floor(mirror() * (i + 1)));
      [expected[i], expected[j]] = [expected[j] as ShowcaseKey, expected[i] as ShowcaseKey];
    }
    expect(shown.slice(0, A.length)).toEqual(expected);
  });

  it("R1743000 a refill never starts with the stat shown, whatever the seed, and never repeats it twice in a row", () => {
    for (let seed = 1; seed <= 50; seed += 1) {
      const random = seeded(seed);
      let bag: ShowcaseBag = EMPTY_BAG;
      let last: ShowcaseKey | null = null;
      for (let i = 0; i < 40; i += 1) {
        bag = nextInBag(bag, A, random);
        expect(bag.shown).not.toBe(last);
        last = bag.shown;
      }
      const spent: ShowcaseBag = { shown: "toppled", left: [] };
      expect(nextInBag(spent, ["toppled", "coveted"], seeded(seed)).shown).toBe("coveted");
    }
  });

  it("R1743000 a bag keeps only the keys still held, refills when none are left, and a lone or no stat is the whole bag", () => {
    const bag: ShowcaseBag = { shown: "toppled", left: ["coveted", "faithful", "survivor"] };
    expect(nextInBag(bag, ["toppled", "faithful", "survivor"], seeded(1))).toEqual({ shown: "faithful", left: ["survivor"] });
    expect(nextInBag(bag, ["toppled", "faithful"], seeded(1))).toEqual({ shown: "faithful", left: [] });
    // Nothing left of the round held: a new round of those held, and the shown one not first.
    const refilled = nextInBag(bag, ["toppled", "record", "fallen"], seeded(1));
    expect(refilled.shown).not.toBe("toppled");
    expect([refilled.shown, ...refilled.left].sort()).toEqual(["fallen", "record", "toppled"]);
    // One stat is always itself, and none is nothing, with no draw either way.
    const never: RandomSource = () => {
      throw new Error("no draw wanted");
    };
    expect(nextInBag({ shown: "toppled", left: [] }, ["toppled"], never)).toEqual({ shown: "toppled", left: [] });
    expect(nextInBag(EMPTY_BAG, [], never)).toEqual({ shown: null, left: [] });
  });
});

describe("R711000 the showcase groups its counts", () => {
  it("R711000 recordLine groups games, won, lost and drawn but not the percent", () => {
    const stats = tally({}, 1234, { wins: 700, losses: 534, draws: 0 });
    expect(recordLine(stats)).toBe(`${formatNumber(1234)} games: 700 won, 534 lost (57% won)`);
    const drawn = tally({}, 2000, { wins: 1000, losses: 999, draws: 1 });
    expect(recordLine(drawn)).toBe(`${formatNumber(2000)} games: ${formatNumber(1000)} won, 999 lost, 1 drawn (50% won)`);
  });

  it("R711000 every showcase line groups its thousands", () => {
    const stats = showcaseStats(RICH_IN_THOUSANDS, PICK, seeded(2));
    // Every stat is still drawn but One-hit wonder, which needs a card played exactly once.
    expect(stats.map((stat) => stat.key)).toEqual(SHOWCASE_KEYS.filter((key) => key !== "oneHitWonder"));
    expect(stats.filter((stat) => /\d{4}/.test(stat.line())).map((stat) => [stat.key, stat.line()])).toEqual([]);
    expect(statOf(RICH_IN_THOUSANDS, "workhorse")?.line()).toBe(`dealt ${formatNumber(312_000)} damage`);
  });
});
