// Polish 6, slice B: the rules-text tokenizer and the glossary (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, behaviors B10–B11), now
// jackioh-shared's (#3106): the glossary is its data file and the tokenizer is asked of the module (`richWords`),
// so these still hold what a face prints to the spec; the rendered half of B10 is in CardFace.test.tsx. The glossary's rules are its
// own reviewed data, in a player's words (#133), so nothing here compares a sentence with the spec's:
// the tie is structure, the term names in the first column of the three tables of spec/06-keywords/.
// A row added without a glossary entry fails; a reworded rule fails nothing.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, UNPRINTED_KEYWORD_KINDS, fillParams, type KeywordKind } from "@jackioh/shared";

import { KEYWORD_MARK } from "./keywordMarks.ts";
import {
  GLOSSARY,
  PLAIN_SPELLINGS,
  RULED_TERMS,
  SHORT_REMINDERS,
  SHORT_TERMS,
  termsIn,
  tokenizeRules,
  type GlossaryEntry,
  type GlossaryTermId,
  type RulesToken,
  type StatusTermId,
  type TriggerTermId,
  type VerbTermId,
} from "../test/faceData.ts";

/* helpers */

/**
 * The spec's keyword notes (§6, one note a subsection in `spec/06-keywords/`) and its card-types note
 * (§5), read for ids only (#133). Paths, not `new URL("…", import.meta.url)`, which Vite rewrites into
 * an asset URL `readFileSync` refuses.
 */
const SPEC_DIR = join(dirname(fileURLToPath(import.meta.url)), "../../../../spec");
const CARD_TYPES_NOTE = join(SPEC_DIR, "05-card-types.md");

type TableSection = "§6.1" | "§6.2" | "§6.3";
const TABLE_SECTIONS: readonly TableSection[] = ["§6.1", "§6.2", "§6.3"];
const KEYWORD_NOTES: Readonly<Record<TableSection, string>> = {
  "§6.1": "06-keywords/6.1-unit-keywords.md",
  "§6.2": "06-keywords/6.2-triggers-and-timing.md",
  "§6.3": "06-keywords/6.3-actions-and-verbs.md",
};

function headingIds(note: string): string[] {
  return readFileSync(note, "utf8")
    .split("\n")
    .flatMap((line) => /^### (\d+\.\d+) /.exec(line)?.slice(1, 2) ?? []);
}

/**
 * The first cell of every row of one §6 table, the section's first: its term names. No other cell is
 * read, and a later table is no term table (§6.3's table of where a Buff or a Nerf is live, R3888000).
 */
function rowNames(section: TableSection): string[] {
  const note = KEYWORD_NOTES[section];
  const lines = readFileSync(join(SPEC_DIR, note), "utf8").split("\n");
  const start = lines.findIndex((line) => line.startsWith(`### ${section.slice(1)} `));
  if (start < 0) throw new Error(`spec/${note} has no ${section} heading`);
  const names: string[] = [];
  for (const line of lines.slice(start + 1)) {
    if (line.startsWith("#")) break;
    if (line.startsWith("|")) names.push(line.split("|")[1]?.trim() ?? "");
    else if (names.length > 0) break;
  }
  // The first two are the header row and its separator.
  return names.slice(2);
}

/**
 * The §6 rows that are rules vocabulary, not words a card prints as a term, so the glossary has no
 * entry for them (Make Radiant's rule is Radiant's, under §5.2); Stinkyscape's stay here until its
 * cards print them as terms. A new row goes here or into the glossary, or the first B11 test fails.
 */
const RULES_ONLY_ROWS: Readonly<Record<TableSection, readonly string[]>> = {
  "§6.1": [
    "Can't attack or be attacked",
    "A keyword while a condition holds",
    "Luck-based",
    "Luck X",
    // R1846000: card metrics; the Stinkyscape cards that name them bring their terms.
    "BUSTED",
    "Complicated",
    // R5558000: the ladder the two are the top of, which no card prints yet.
    "Complexity levels",
    // R1849000, R1849005: Stinkyscape's.
    "Immune to Spell Damage",
    // R5721000: Evasive replaced it, so no card prints it; the §6.1 row stays as engine vocabulary.
    "Can't be attacked",
    "Gauntlet lanes",
  ],
  "§6.2": [
    "Cry and Death",
    // R3134002: Heroic Power's Cry took its place, so no card prints it; the engine still runs the hook.
    "Start of Game",
    "After this is attacked",
    "Trigger multiplier",
    "Hand and deck triggers",
    'Replacement ("would … instead")',
    "Targets chosen randomly",
    "Fatigue",
    "Attack summon",
    "In N turns",
    // R1849008, R1849009: Stinkyscape's.
    "When one of your Units is attacked",
    "Chance to reveal",
    // R2199000: TG #31 Level Up! prints no such term.
    "After one of your Units attacks",
    // R2285000, R2285001, R2396000: the three attack timings, rules only; the cards print them in their
    // own words.
    "When this attacks",
    "Whenever this attacks",
    "After this attacks",
    // R3572000: its Frozen is §6.1's status ("Frozen"), which the glossary names; the row is a trigger on it.
    "When this is Frozen",
    // R3558001, R3558002, R3558006, R3558007: Stinkyscape+'s hand and deck rows; the cards print each in their own
    // words ("The card to the right of this …", "When your exile has 5 cards cast this").
    "Hand aura",
    "When they meet",
    "Cast from the deck",
    // R7770001: Vainglorious's timing, which its cards print in their own words ("End of EITHER player's turn")
    // and the glossary names once the set ships.
    "End of either player's turn",
  ],
  "§6.3": [
    "Summon",
    "Destroy",
    "Sacrifice",
    "Discard",
    "Heal X",
    "Mana / gain mana",
    // R3572000: rows the Stinkyscape+ parts (#3535 to #3571) added to §6.3: the spec states their rules and the
    // glossary names none of them, the card text printing each in plain words.
    "Kill deadline",
    "Side snapshot",
    "Secret pick",
    "Evolve all cards in your deck",
    "Random cards",
    "Open a Black Hole",
    "Slash the board",
    "Line damage",
    "Chain lightning",
    "Damage chains",
    "Sweep",
    "Summon onto an occupied zone",
    // R5048000: Crush is a verb a card's text calls, no keyword ("destroying the Units there"), and the
    // backrow summon stands Toxopid's Flexible Legs; neither is printed as a term.
    "Crush",
    "Summon into a backrow zone",
    "Summon Starships",
    "Launch a random Starship",
    "Summon copies of a Starship",
    "Exile a whole board",
    // R5700060: the FvH Call to Chaos edition's lasting GIGA, printed in plain words.
    "Units and Field Spells are GIGA",
    // R3548003: Refresh gives back Activates, never mana.
    "Refresh",
    // R3548004: infinite mana spends nothing.
    "Infinite mana",
    // R3548002: the game-wide Warhero worth.
    "Warhero Token's worth",
    "Lose health",
    "Draw",
    "Add to hand",
    "Shuffle into",
    "Make Radiant",
    // R5681000: Stinkyscape++ #9's verb, which the card prints in plain words around §6.1's Dormant ("Make every
    // face-up permanent Dormant for 3 turns").
    "Make Dormant",
    "De-Radiant",
    "Grant tag",
    // R7770000, R7770007: Vainglorious's verbs, printed in plain words by cards of a set that has not shipped.
    "Attack down this lane",
    "Linked pair",
    // R7770009 to R7770011: Lyra's (VG #106) Heroic options, likewise.
    "Move to a zone",
    "Lane sigil",
    "Bulwark",
    "Grant an ability",
    "Do N at random",
    "Immune to damage",
    "Lose all mana",
    "Extra turn",
    "Autopilot",
    "Keep a secret",
    "Guess a secret",
    "Answer questions in a row",
    "Alternative win condition",
    // #1843 (R1843000, R1843002): Stinkyscape's.
    "Vote to remove",
    "Escape the Universe",
    "Switch position",
    "Forced attack",
    "Cancel an attack",
    "Cost",
    "Cast",
    "Swap",
    "Rotate",
    "Replace",
    "Craft",
    // R1185002, R1185001: M+ #21's set and M+ #1.1's raised play count, plain as Hearthstone prints them.
    "Set stats",
    "Raise a play count",
    // R1848001–R1848006: Stinkyscape's spell verbs; its cards may make a term of one (Inflation).
    "Trample onto adjacent Units",
    "Next Spell keyword",
    "Set X",
    "Melee",
    "Inflation",
    // R1840000–R1840006: Stinkyscape's Resources and Credits, explained on the cards that use them.
    "Gain a Resource",
    "Credits",
    // R1853000–R1853005: Stinkyscape's Marketplace, shown by the board's shop (game/Marketplace.tsx).
    "Marketplace",
    // R1854000–R1854004: Stinkyscape's staged Quests.
    "Quest stages",
    "Complete the current stage",
    "Hear back",
    "Steal mana crystals",
    // R1844000, R1844001, R1844002: Stinkyscape's M10.
    "Autopilot aura",
    "Pareto hint",
    "Do something helpful",
    // R1845000, R1845002: engine primitives; the Stinkyscape cards that print them (#123, #77) give them
    // glossary entries.
    "Hidden Nerf",
    "Trade offer",
    // R1847000: the starscape map; Stinkyscape #148 (S23) may move it into the glossary.
    "Starscape map",
    // R1850000–R1850005: #1850's card-on-card verbs; Stinkyscape's cards (#1836) may make a term of one (Duo, Squad).
    "Copy a Unit's text",
    "Duo / Squad",
    "Exile aura",
    "Hold beneath",
    "Cast it for yourself",
    "Radiant at N keywords",
    // R1855000–R1855003: engine primitives that Anomaly Found! and Scanning Probes (S20) explain on their own faces.
    "Replace your board",
    "Scan for an Anomaly",
    // R1859007: the War Doctrines' "your Units have X", plain as Hearthstone prints it.
    "Units have keyword",
    // R1870000, R1870001, R1870002, R1870004, R1870007: Stinkyscape's Terminus texts (S22), in plain words.
    "Exile all, piles whole",
    "Gain Echo",
    "Units keyword next turn",
    "Keyword for good",
    // R1876000, R1876001: ZolarKeth's verbs, its own face's words, no term of their own.
    "Another card's Activate",
    // R1849003, R1869002, R1863000: the M12 audit's rows for verbs §6.3 lacked (#2176), in plain words.
    "Reflect damage",
    "May attack again",
    "Watch first plays",
    // R4353020: S+ #79 A Glimpse into the Endless Sea's line and its badge, plain words like Immune to damage's row.
    "Immune to fatigue damage",
    // R4587000, R4588000, R4588001, R4588005: the Infinite Assault's verbs (§8.13, #4587, #4588), which its cards
    // print in plain words ("this turn", "Double the Attack and Health", "your cheapest Unit").
    "Buff this turn",
    "Units attack this turn",
    "Units keyword this turn",
    "Double stats",
    "Cheapest or highest-Attack Unit",
    // R5237000–R5237011, R5238001–R5238011: the held Felinors vs Humans set's verbs (§8.14), which its cards print in
    // plain words ("Your cards have", "for two turns", "Immune to Humans", "Secretly choose one").
    "Summon watch",
    "Grant for turns",
    "Raise the mana cap",
    "Stay summoning-sick",
    "Units have stats",
    "Cards have keyword",
    "Harm passes a tag by",
    "Immune to a tag",
    "Log 2 utility",
    "Secret keyword",
    "Play onto either side",
    "Watch deaths",
    "Raise Woozy",
  ],
};

function rowOf(entry: GlossaryEntry): string {
  return entry.row ?? entry.id;
}

function isShort(id: GlossaryTermId): id is (typeof SHORT_TERMS)[number] {
  return (SHORT_TERMS as readonly string[]).includes(id);
}

const TRIGGERS: readonly TriggerTermId[] = [
  "Cry",
  "Death",
  "Start of turn",
  "End of turn",
  "Once per turn",
  "Aura",
  "Combo",
  "Echo",
  "Cast on draw",
  "Quickdraw",
  "Float",
  "Activate",
  // Issue #9658: Vainglorious's Alt-Attack (R5865208).
  "Alt-Attack",
  "When this awakens",
  "When launched",
  "Evolves when",
  // R5236030: Felinors vs Humans' Endless Evolve, §6.2's.
  "Endless Evolve",
  // R5865551: Vainglorious's Cast on Discard (R5865010).
  "Cast on Discard",
];

/** R512: §6.1's statuses that are not keyword kinds. */
const STATUSES: readonly StatusTermId[] = [
  "Only Units in this lane can attack this",
  "Berserk",
  "Frozen",
  "Dormant",
  "Combat keyword",
  // R8007000: the Vainglorious rank system's word, a status with no keyword kind (R7771000).
  "Rank",
];

const VERBS_6_3: readonly VerbTermId[] = [
  "Discover",
  "Tribute",
  "Embiggened",
  "Recruit",
  "Fuse",
  "Transform",
  "Vanilla",
  "Lock",
  "Choose one",
  "Counter",
  "Steal",
  "Unlock",
  "Flicker",
  "Bounce",
  "Nerf",
  "Buff",
  "Plague Counter",
  "Set health",
  "Redirect",
  "Trigger a Cry",
  "Two-Man",
  "Allure",
  "Freeze",
  "Awaken",
  "Launch",
  "Jade Counter",
  "Exile",
  "Mark in a hand",
  // R3572000: the verbs and counters of #3535 and #3540: Evolve, Burn and Toxic, and Replenish (R364).
  "Evolve",
  "Burn",
  "Toxic",
  "Replenish",
  // R4751000: Overload (X) is the printed name of the next-turn mana loss (§6.3).
  "Overload",
  // R5865551: Vainglorious's Heroic (R5865020), its Mighty play's label an alias.
  "Heroic",
  // R7760000, R7760010: the VG set's Once Per Game mark and Disciple tag (#7760).
  "Once Per Game",
  "Disciple",
  // R9686000: a Bound hand card can't be played for its turns.
  "Bind",
  // #10376: Jlore Jlards' (§19), which its cards and its shop print.
  "Valor",
  "Invoke",
  "Locked pile",
];

/** #10376: the counts and the prize of Jlore Jlards' table, which §19 states and §6 has no row for. */
const JLARDS_COUNTS: readonly GlossaryTermId[] = ["Buy", "Glory", "Prophet"];

/**
 * The marks as Card.tsx drew them, kept unchanged, among them R346's PI, R636's WF, R637's TE, R1220's
 * UT, R1086's MG, #783's RG FL CK CR FB, R1838000's TD, R1852000's SP SS and R2657000's CD; R3572000 adds
 * the eight of #3535 (GG FX FZ EA WZ, and the unprinted EV BU TX).
 */
const MARKS: Readonly<Record<KeywordKind, string>> = {
  Taunt: "TA",
  Rush: "RU",
  Charge: "CH",
  "First Strike": "FS",
  Poisonous: "PO",
  Lifesteal: "LS",
  Reborn: "RB",
  "Divine Shield": "DS",
  Trample: "TR",
  Cleave: "CL",
  Pierce: "PI",
  Indestructible: "ND",
  Immutable: "IM",
  Stack: "ST",
  "Can't attack": "NA",
  Armor: "AR",
  Lucky: "LK",
  Animated: "AN",
  "Animated on your turn": "AT",
  Brittle: "BR",
  "Spell Damage": "SD",
  "Immune to Spells": "IS",
  Windfury: "WF",
  Temporary: "TE",
  Deft: "DE",
  Untributable: "UT",
  Equip: "EQ",
  Ranged: "RG",
  Flying: "FL",
  Cloaked: "CK",
  Crater: "CR",
  Flashback: "FB",
  Tradable: "TD",
  "Starship Piece": "SP",
  Starship: "SS",
  "Can't Defend": "CD",
  Evolve: "EV",
  Burn: "BU",
  Toxic: "TX",
  GIGA: "GG",
  Wide: "WD",
  "Two-Man-L": "ML",
  "Two-Man-R": "MR",
  Flexible: "FX",
  Frenzy: "FZ",
  Evasive: "EA",
  Woozy: "WZ",
  // The Felinors vs Humans kinds (R5236031).
  Durability: "DU",
  Fragile: "FR",
  Unlucky: "UL",
  // The Vainglorious set's Crit (R5865000).
  Crit: "CT",
  // #7760's Disenchant (R7760020); DE is Deft's.
  Disenchant: "DN",
};

type Term = { text: string; term: GlossaryTermId };

function termsOf(text: string): Term[] {
  return tokenizeRules(text).flatMap((token: RulesToken) =>
    token.kind === "term" ? [{ text: token.text, term: token.term }] : [],
  );
}

function joined(text: string): string {
  return tokenizeRules(text)
    .map((token) => token.text)
    .join("");
}

const ALL_TEXTS: readonly { where: string; text: string }[] = Object.values(CATALOG).flatMap((card) => [
  { where: `${card.id} base`, text: card.base.text },
  { where: `${card.id} radiant`, text: card.radiant.text },
]);

/* B10 */

describe("B10: tokenizeRules and termsIn", () => {
  it("B10 'Cry: deal 2' is the term 'Cry:' followed by plain text", () => {
    expect(termsOf("Cry: deal 2")).toEqual([{ text: "Cry:", term: "Cry" }]);
    expect(joined("Cry: deal 2")).toBe("Cry: deal 2");
  });

  it("R636 R637 Windfury and Temporary are terms in a card's text, each with the glossary entry the SPEC row gives", () => {
    expect(termsOf("Windfury. Temporary")).toEqual([
      { text: "Windfury", term: "Windfury" },
      { text: "Temporary", term: "Temporary" },
    ]);
    expect([GLOSSARY.Windfury, GLOSSARY.Temporary].map((entry) => [entry.section, entry.rule])).toEqual([
      ["§6.1", "Can attack twice each turn"],
      [
        "§6.1",
        "At the end of its owner's turn the count drops by 1; at 0 the card is discarded from their hand. Temporary alone is Temporary 1",
      ],
    ]);
  });

  it("R781005 R1025000 R1615000 R3551004 combat keywords are a term the cards that draw them print, its entry listing the fifteen", () => {
    expect(termsOf("Aura: Has 5 random combat keywords.")).toEqual([
      { text: "Aura:", term: "Aura" },
      { text: "combat keywords", term: "Combat keyword" },
    ]);
    expect(termsOf("Give a Unit +3/+3 and 1 random combat keyword.")).toEqual([
      { text: "combat keyword", term: "Combat keyword" },
    ]);
    const entry = GLOSSARY["Combat keyword"];
    expect(entry.section).toBe("§6.1");
    for (const word of ["Taunt", "Flying", "Ranged", "Deft", "Trample", "Frenzy"]) {
      expect(entry.rule).toContain(word);
    }
    // R1025000: Armor and Spell Damage are not in the pool; R1615000: nor are Charge and Indestructible.
    for (const word of ["Armor", "Spell Damage", "Charge", "Indestructible"]) {
      expect(entry.rule).not.toContain(word);
    }
  });

  it("R4353000 R4353001 R4353002 R781003 R5113000 Indestructible, Immutable, Evasive and Vanilla read the rules the SPEC rows give", () => {
    expect(termsOf("Indestructible, Immutable")).toEqual([
      { text: "Indestructible", term: "Indestructible" },
      { text: "Immutable", term: "Immutable" },
    ]);
    expect(
      [GLOSSARY.Indestructible, GLOSSARY.Immutable, GLOSSARY.Evasive, GLOSSARY.Vanilla].map((entry) => [
        entry.section,
        entry.rule,
      ]),
    ).toEqual([
      [
        "§6.1",
        "Can't be destroyed or damaged, can't be in Defense Position and never has Taunt, and a Unit with it is Immutable; can be exiled or tributed",
      ],
      ["§6.1", "Text, stats and keywords can't be changed by other cards"],
      [
        "§6.1",
        "No attack may target it, and it can't be in Defense Position. While in play, Spells and Field Spells can't target it",
      ],
      ["§6.3", "Remove a unit's text and return it to its printed stats"],
    ]);
  });

  it("R49 Deft is a term in a card's text, with the glossary entry the SPEC row gives", () => {
    expect(termsOf("Charge, Deft")).toEqual([
      { text: "Charge", term: "Charge" },
      { text: "Deft", term: "Deft" },
    ]);
    expect([GLOSSARY.Deft].map((entry) => [entry.section, entry.rule])).toEqual([
      ["§6.1", "Can attack and switch position in the same turn"],
    ]);
  });

  it("B10 'Armor 2' is one term", () => {
    expect(termsOf("Armor 2")).toEqual([{ text: "Armor 2", term: "Armor" }]);
    expect(joined("Armor 2")).toBe("Armor 2");
  });

  it("B10 'Start of turn:' is the Start of turn term", () => {
    expect(termsOf("Start of turn: gain 1 mana")).toEqual([{ text: "Start of turn:", term: "Start of turn" }]);
  });

  it("B10 'End of turn:' is the End of turn term", () => {
    expect(termsOf("End of turn: heal to full")).toEqual([{ text: "End of turn:", term: "End of turn" }]);
    expect(termsIn(played("classic-065"))[0]).toBe("End of turn");
  });

  it("B10 'Once per turn' matches its exact label", () => {
    expect(termsOf('each "Once per turn, spend X"')).toEqual([{ text: "Once per turn", term: "Once per turn" }]);
  });

  it("R3134002 'Start of game' is no term: no card prints it, so its §6.2 row is rules-only", () => {
    expect(termsOf("Start of game: gain a power")).toEqual([]);
    expect("Start of game" in GLOSSARY).toBe(false);
  });

  it("R5721000 'Can't be attacked' is no term: Evasive is the one printed term for it, so its §6.1 row is rules-only", () => {
    expect(termsOf("Can't be attacked")).toEqual([]);
    expect(termsOf("Give a Unit Evasive. It Can't be attacked.")).toEqual([{ text: "Evasive", term: "Evasive" }]);
    expect("Can't be attacked" in GLOSSARY).toBe(false);
    for (const text of PLAYED_TEXTS) {
      const found: readonly string[] = termsIn(text.text);
      expect(found, text.where).not.toContain("Can't be attacked");
    }
    expect(termsIn(played("classicplus-051"))).toContain("Evasive");
    expect(termsIn(played("stinkyscapeplus-046", "radiant"))).toContain("Evasive");
  });

  it("B10 matching is case-sensitive: 'taunt', 'cry:' and 'choose one' stay text", () => {
    for (const text of ["taunt", "cry: deal 2", "choose one: a or b", "may tribute enemy units", "DIVINE SHIELD"]) {
      expect(termsOf(text), text).toEqual([]);
      expect(joined(text), text).toBe(text);
    }
  });

  it("B10 a term glued to a letter or digit on either side stays text: 'Locking', 'Rushing', 'Rush2', 'unTaunt'", () => {
    for (const text of ["Locking", "Rushing", "Rush2", "unTaunt", "XRush", "Crying", "Deathless", "Tauntx"]) {
      expect(termsOf(text), text).toEqual([]);
      expect(joined(text), text).toBe(text);
    }
  });

  it("B10 punctuation and spaces are word boundaries: 'Lock its zone', '(Taunt)', 'Rush.'", () => {
    expect(termsOf("Destroy target backrow card; Lock its zone")).toEqual([{ text: "Lock", term: "Lock" }]);
    expect(termsOf("(Taunt)")).toEqual([{ text: "Taunt", term: "Taunt" }]);
    expect(termsOf("Rush.")).toEqual([{ text: "Rush", term: "Rush" }]);
    expect(joined("Rush.")).toBe("Rush.");
  });

  it("B10 multi-word terms are one token: Divine Shield, First Strike, Can't attack, Cast on draw, Choose one", () => {
    expect(termsOf("Rush, Taunt, Lifesteal, Divine Shield")).toEqual([
      { text: "Rush", term: "Rush" },
      { text: "Taunt", term: "Taunt" },
      { text: "Lifesteal", term: "Lifesteal" },
      { text: "Divine Shield", term: "Divine Shield" },
    ]);
    expect(termsOf("First Strike")).toEqual([{ text: "First Strike", term: "First Strike" }]);
    expect(termsOf("Can't attack. Death: steal all enemy units")).toEqual([
      { text: "Can't attack", term: "Can't attack" },
      { text: "Death:", term: "Death" },
      // R910000: a lower-case verb bolds mid-sentence.
      { text: "steal", term: "Steal" },
    ]);
    expect(termsOf("Cast on draw: take 1 damage")).toEqual([{ text: "Cast on draw:", term: "Cast on draw" }]);
    expect(termsOf("Choose one: bounce all units")).toEqual([{ text: "Choose one:", term: "Choose one" }]);
  });

  it("B10 the match extends over ' <digits|X>' and then ':': 'Combo 2:', 'Combo X:', 'Lucky 1', 'Tribute 3'", () => {
    expect(termsOf("Combo 2: draw 1")).toEqual([{ text: "Combo 2:", term: "Combo" }]);
    expect(termsOf("Combo X: deal X damage")).toEqual([{ text: "Combo X:", term: "Combo" }]);
    expect(termsOf("Lucky 1 (two rolls, keep the success)")).toEqual([{ text: "Lucky 1", term: "Lucky" }]);
    expect(termsOf("Armor X")).toEqual([{ text: "Armor X", term: "Armor" }]);
    expect(termsOf("Armor 12")).toEqual([{ text: "Armor 12", term: "Armor" }]);
    expect(termsOf("Tribute 3, Armor 3, Taunt; may tribute enemy units")).toEqual([
      { text: "Tribute 3", term: "Tribute" },
      { text: "Armor 3", term: "Armor" },
      { text: "Taunt", term: "Taunt" },
    ]);
  });

  it("B10 anything but a space then digits or X is not absorbed: 'Echo +1', 'Choose 2'", () => {
    expect(termsOf("The next Spell you play gains Echo +1")).toEqual([{ text: "Echo", term: "Echo" }]);
    // "Choose" alone is not a term; only "Choose one" is.
    expect(termsOf("Choose 2")).toEqual([]);
  });

  it("B10 tokens are lossless for every catalog text, and every term is a glossary id at word boundaries", () => {
    const ids = new Set<string>(Object.keys(GLOSSARY));
    for (const { where, text } of ALL_TEXTS) {
      const tokens = tokenizeRules(text);
      expect(tokens.map((token) => token.text).join(""), where).toBe(text);

      let offset = 0;
      for (const token of tokens) {
        if (token.kind === "term") {
          expect(ids.has(token.term), `${where}: ${token.term}`).toBe(true);
          const entry = GLOSSARY[token.term];
          const spellings = [entry.label, ...entry.aliases];
          expect(
            spellings.some((spelling) => token.text.startsWith(spelling)),
            `${where}: "${token.text}" starts with a spelling of ${token.term}`,
          ).toBe(true);
          const before = text.charAt(offset - 1);
          const after = text.charAt(offset + token.text.length);
          expect(/[A-Za-z0-9]/.test(before), `${where}: "${token.text}" has a letter before it`).toBe(false);
          expect(/[A-Za-z0-9]/.test(after), `${where}: "${token.text}" has a letter after it`).toBe(false);
        }
        offset += token.text.length;
      }
    }
  });

  it("R1563000 Float bolds as one term: Floats, the Float and Float reduces cost", () => {
    expect(termsIn("Reveals when any player Floats: Summon an X/X Bread Token for you. X = the Float.")).toEqual([
      "Float",
    ]);
    expect(termsIn("Make every card in your hand Radiant.\nFloat reduces cost.")).toEqual(["Radiant", "Float"]);
  });

  it("B10 real card texts: Cry, Death, Combo, Cast on draw, Radiant and keywords are marked", () => {
    expect(termsIn("Cry: destroy target enemy non-Human unit")).toEqual(["Cry"]);
    expect(termsIn("Reborn; Death: all your other units become Radiant")).toEqual(["Reborn", "Death", "Radiant"]);
    expect(termsIn("Combo 3: draw 3; otherwise nothing")).toEqual(["Combo"]);
    expect(termsIn("Cast on draw: the opponent's next mana refresh is 1 lower")).toEqual(["Cast on draw"]);
    expect(termsIn("Deal 2 damage to a target, Lifesteal")).toEqual(["Lifesteal"]);
    expect(termsIn("Recruit 3 Units costing 1 or less")).toEqual(["Recruit"]);
    expect(termsIn("When the opponent plays a Unit: Transform it into a Sheep Token")).toEqual(["Transform"]);
  });

  it("B10 termsIn lists distinct terms in order of first appearance", () => {
    expect(termsIn("Tribute 3, Armor 3, Taunt; may tribute enemy units")).toEqual(["Tribute", "Armor", "Taunt"]);
    expect(termsIn("Rush; Rush, Rush.")).toEqual(["Rush"]);
    expect(termsIn("Start of your turn: x. Start of turn: y. End of turn: z")).toEqual(["Start of turn", "End of turn"]);
    expect(termsIn("Armor 1; Taunt; Armor 2")).toEqual(["Armor", "Taunt"]);
  });

  it("B10 empty or term-free text gives no terms", () => {
    expect(tokenizeRules("").filter((token) => token.kind === "term")).toEqual([]);
    expect(joined("")).toBe("");
    expect(termsIn("")).toEqual([]);
    expect(termsIn("taunt, Locking, choose one, Rushing")).toEqual([]);
    expect(termsIn("   ")).toEqual([]);
  });
});

/* B11 */

describe("B11: GLOSSARY and KEYWORD_MARK", () => {
  it("B11 every row of the spec's §6.1–§6.3 tables is a glossary term of its section or a rules-only row, and nothing else is", () => {
    const entries = Object.values(GLOSSARY);
    for (const section of TABLE_SECTIONS) {
      const rows = rowNames(section);
      expect(rows.length, section).toBeGreaterThan(0);
      expect(new Set(rows).size, `${section}: a row name is repeated`).toBe(rows.length);

      const terms = entries.filter((entry) => entry.section === section).map(rowOf);
      const rulesOnly = RULES_ONLY_ROWS[section];
      expect(terms.filter((name) => rulesOnly.includes(name)), `${section}: a term is also rules-only`).toEqual([]);
      expect([...terms, ...rulesOnly].sort(), section).toEqual([...rows].sort());
    }
    // Radiant is §5.2's, which has no table: its section is there.
    expect(GLOSSARY.Radiant.section).toBe("§5.2");
    expect(headingIds(CARD_TYPES_NOTE)).toContain("5.2");
  });

  it("B11 R373 one entry per KEYWORD_KINDS kind, under §6.1, each with a rule", () => {
    for (const kind of KEYWORD_KINDS) {
      const entry = GLOSSARY[kind];
      expect(entry, kind).toBeDefined();
      expect(entry.id, kind).toBe(kind);
      expect(entry.section, kind).toBe("§6.1");
      expect(entry.rule.trim(), kind).not.toBe("");
    }
  });

  it("B11 KEYWORD_MARK keeps the two-letter marks Card.tsx used, for exactly the 18 kinds", () => {
    expect(KEYWORD_MARK).toEqual(MARKS);
  });

  it("B11 KEYWORD_MARK as a page load builds it keeps every kind's mark", async () => {
    // The table is built as its module loads, so it is loaded afresh inside the test (`vi.resetModules()`):
    // Stryker runs a mutant of a value built at load only against the tests that load its module (#3518).
    vi.resetModules();
    const fresh = await import("./keywordMarks.ts");
    expect(fresh.KEYWORD_MARK).toEqual(MARKS);
  });

  it("B11 KEYWORD_MARK has a distinct two-letter mark for every keyword kind, patch v0.2.0's included", () => {
    // R3572000: the three kinds no card prints (R3535002) have a mark too: a view may carry any `KeywordKind`.
    const kinds = [...KEYWORD_KINDS, ...UNPRINTED_KEYWORD_KINDS];
    expect(Object.keys(KEYWORD_MARK).sort()).toEqual([...kinds].sort());
    const marks = kinds.map((kind) => KEYWORD_MARK[kind]);
    for (const [index, mark] of marks.entries()) expect(mark, kinds[index]).toMatch(/^[A-Z]{2}$/);
    expect(new Set(marks).size).toBe(marks.length);
  });

  it("B11 every §6.2 term is an entry under §6.2, a short term with its reminder", () => {
    for (const id of TRIGGERS) {
      const entry = GLOSSARY[id];
      expect(entry, id).toBeDefined();
      expect(entry.id, id).toBe(id);
      expect(entry.section, id).toBe("§6.2");
      expect(entry.rule.trim(), id).not.toBe("");
      if (isShort(id)) expect(entry.rule, id).toBe(SHORT_REMINDERS[id]);
    }
  });

  it("B11 R500 Cry states §6.2's ruling, short: played or cast, never onto the field another way", () => {
    const rule = GLOSSARY.Cry.rule;
    expect(rule).toBe(SHORT_REMINDERS.Cry);
    expect(rule).not.toContain("enters the field");
    expect(rule).toMatch(/play this card/);
    expect(rule).toMatch(/casts it/);
    expect(rule).toMatch(/^[^.]*\. Never /);
    expect(RULED_TERMS).toEqual(["Cry"]);
  });

  it("R500 Cry and Tribute are short reminders, each a single line in a player's words", () => {
    expect([...SHORT_TERMS]).toEqual(["Cry", "Tribute"]);
    expect(GLOSSARY.Tribute.rule).toBe(SHORT_REMINDERS.Tribute);
    expect(GLOSSARY.Tribute.section).toBe("§6.3");
    for (const id of SHORT_TERMS) {
      expect(SHORT_REMINDERS[id], id).not.toMatch(/\n|\(R\d+\)|library|sacrific/i);
    }
    // Tribute's reminder is Units only (R428).
    expect(SHORT_REMINDERS.Tribute).toContain("Units");
    expect(SHORT_REMINDERS.Tribute).not.toMatch(/permanent|backrow/i);
  });

  it("B11 every §6.3 term is an entry under §6.3, and Radiant under §5.2 with a non-empty rule", () => {
    for (const id of VERBS_6_3) {
      const entry = GLOSSARY[id];
      expect(entry, id).toBeDefined();
      expect(entry.id, id).toBe(id);
      expect(entry.section, id).toBe("§6.3");
      expect(entry.rule.trim(), id).not.toBe("");
      if (isShort(id)) expect(entry.rule, id).toBe(SHORT_REMINDERS[id]);
    }
    const radiant = GLOSSARY.Radiant;
    expect(radiant.id).toBe("Radiant");
    expect(radiant.section).toBe("§5.2");
    expect(radiant.rule.trim()).not.toBe("");
  });

  it("R373 the glossary says deck for the rules' library and tribute for sacrifice, and never the old words", () => {
    expect(GLOSSARY.Recruit.rule).toBe("Summon from deck, scanning top down");
    expect(GLOSSARY.Radiant.rule).toContain("In hand or deck");
    expect(GLOSSARY.Indestructible.rule).toContain("tributed");
    // R500: Tribute's reminder is short and says Units, not the rules' "sacrifice".
    expect(GLOSSARY.Tribute.rule).toBe("Playing this also costs X of your Units, which go to the graveyard");
    // Backrow zone reads backrow, and the retired turn-trigger prose reads label-style.
    expect(GLOSSARY["Animated on your turn"].rule).toBe("A Unit on your turn; back in its backrow on your opponent's");
    expect(GLOSSARY.Brittle.rule).toMatch(/^At the start of turn, /);
    for (const entry of Object.values(GLOSSARY)) {
      expect(entry.rule, entry.id).not.toMatch(/\blibrar(y|ies)\b|\bsacrific|\bbounce\b|\bbackrow zone\b/i);
      // #45: no glossary rule uses any other word the vocabulary table retired.
      expect(entry.rule, entry.id).not.toMatch(/\b(at the (start|end)( and end)? of your turn|(start|end) of your turn)\b/i);
      expect(entry.rule, entry.id).not.toMatch(/\bEnd your turn\b/);
      expect(entry.rule, entry.id).not.toMatch(/\bStart of Game\b/);
      expect(entry.rule, entry.id).not.toMatch(/\bOnce per Turn\b/);
      expect(entry.rule, entry.id).not.toMatch(/\bthat costs \(/i);
      expect(entry.rule, entry.id).not.toMatch(/\bCost \(/);
      expect(entry.rule, entry.id).not.toMatch(/\bcosting \(/i);
      expect(entry.rule, entry.id).not.toMatch(/\bTrigger the Cry\b/i);
      expect(entry.rule, entry.id).not.toMatch(/\bSet a hero's health\b/i);
      expect(entry.rule, entry.id).not.toMatch(/\bCannot be in Defense Position\b/i);
      expect(entry.rule, entry.id).not.toMatch(/\breturn\b[^.\n]*\bto your hand\b/i);
    }
  });

  it("R512 every §6.1 status a v0.2.0 card prints is an entry under §6.1", () => {
    for (const id of STATUSES) {
      const entry = GLOSSARY[id];
      expect(entry, id).toBeDefined();
      expect(entry.id, id).toBe(id);
      expect(entry.section, id).toBe("§6.1");
      expect(entry.rule.trim(), id).not.toBe("");
    }
    // R2657000: the status "Can't be in Defense Position" is the keyword Can't Defend now, no status.
    expect(Object.keys(GLOSSARY)).not.toContain("Can't be in Defense Position");
  });

  it("R512 R1320 Nerf and Buff are two terms with a §6.3 row each, each rule its own word", () => {
    expect(rowNames("§6.3")).toEqual(expect.arrayContaining(["Nerf", "Buff"]));
    // R1320: the old names are no row and no term; the engine keeps them as identifiers only.
    expect(rowNames("§6.3")).not.toContain("Degrade");
    expect(rowNames("§6.3")).not.toContain("Upgrade");
    expect(Object.keys(GLOSSARY)).not.toContain("Degrade");
    expect(Object.keys(GLOSSARY)).not.toContain("Upgrade");
    expect(rowOf(GLOSSARY.Nerf)).toBe("Nerf");
    expect(rowOf(GLOSSARY.Buff)).toBe("Buff");
    expect(GLOSSARY.Nerf.rule).toBe("Weaken a card: one change per application");
    expect(GLOSSARY.Buff.rule).toBe("Strengthen a card: one change per application");
    expect(GLOSSARY.Nerf.section).toBe("§6.3");
    expect(GLOSSARY.Buff.section).toBe("§6.3");
  });

  it("R1320 a plain stat buff stays plain words: matching is case-sensitive, and a word glued on is no term", () => {
    expect(termsIn("Give a Unit +2/+2, a plain stat change")).toEqual([]);
    // R3572000: since #3572 the lower-case verb the Stinkyscape+ faces print ("then buff them") bolds, as "steal" does (R910000).
    expect(termsIn("Shuffle 3 copies of it into your deck, then buff them")).toEqual(["Buff"]);
    expect(termsIn("Buff it twice. Nerf them")).toEqual(["Buff", "Nerf"]);
    expect(termsIn("Buffed and Nerfed")).toEqual([]);
  });

  it("R512 a ruling's number is no player's word: no rule cites one", () => {
    for (const entry of Object.values(GLOSSARY)) expect(entry.rule, entry.id).not.toMatch(/\(R\d+/);
    expect(GLOSSARY.Activate.rule).toBe(
      'Once per turn on your turn, click the card to do an effect; "Activate X" up to X times per turn, "Activate ♾️" any number of times',
    );
  });

  it("B11 the glossary is exactly those terms, each with a label, a rule and an alias list", () => {
    const expected = [...KEYWORD_KINDS, ...STATUSES, ...TRIGGERS, ...VERBS_6_3, ...JLARDS_COUNTS, "Radiant"].sort();
    expect(Object.keys(GLOSSARY).sort()).toEqual(expected);
    for (const [key, entry] of Object.entries(GLOSSARY)) {
      expect(entry.id, key).toBe(key);
      expect(entry.label.trim(), key).not.toBe("");
      expect(entry.rule.trim(), key).not.toBe("");
      expect(Array.isArray(entry.aliases), key).toBe(true);
    }
  });

  it("B11 the glossary's aliases for retired variants are empty", () => {
    // Every alias is a spelling a card prints, never a retired variant.
    const printed: Readonly<Partial<Record<GlossaryTermId, readonly string[]>>> = {
      "Plague Counter": ["Plague Counters"],
      // R10101000: the cards print the plural, which bolded only its "Starship" before.
      "Starship Piece": ["Starship Pieces"],
      Bounce: ["Bounced", "bounced"],
      "Mark in a hand": ["Mark", "marked"],
      // Issue #814: the lowercase second half of a compound trigger bolds as the term.
      "Start of turn": ["start of turn"],
      "End of turn": ["end of turn"],
      // R781005: the cards print it lower-case, in the singular and the plural.
      "Combat keyword": ["combat keywords", "combat keyword"],
      // R910000: the lower-case and inflected spellings the cards print mid-sentence.
      Tribute: ["Tributes", "Tributed"],
      // R7782000: VG #193 prints the plural.
      Disciple: ["Disciples"],
      // R9686000: "It is Bound for 2 turns."
      Bind: ["Bound"],
      Fuse: ["fuse", "fused", "Fused", "fuses"],
      Transform: ["transform", "transforms"],
      Lock: ["Locked", "lock"],
      Steal: ["steal"],
      Nerf: ["Nerfs"],
      Buff: ["Buffs", "buff", "buffs"],
      Redirect: ["redirected"],
      Exile: ["exile", "exiles", "exiled"],
      // R1174000: Freeze's spellings, "Damage also Freezes" among them; Frozen is its own §6.1 status.
      Freeze: ["freeze", "freezes", "Freezes"],
      // R1563000: Bread and Butter prints "Reveals when any player Floats".
      Float: ["Floats", "Floated"],
      // R1857000: the Stinkyscape set's faces print these mid-sentence, and "fuses" and "Floated" above.
      Allure: ["Allured"],
      // #2521: ZolarKeth's "A University can be Activated at most once each turn" (R2521003).
      Activate: ["Activated", "Activates"],
      // R3572000: the Stinkyscape+ faces print these mid-sentence ("Burns 3", "then buff them", "lock the tile", "is countered",
      // "when it awakens", "is launched", "Evolved Swarm cards", "replenish 2 mana"); "Evolves" is the trigger's own verb.
      Counter: ["countered"],
      Launch: ["launch", "launches", "launched"],
      Evolve: ["evolve", "Evolved", "Evolves"],
      Burn: ["Burns"],
      Replenish: ["replenish"],
      // R4593011: the Infinite Assault's #206 Thought Accelerator prints "Your Dormant Units awaken." (§8.13).
      Awaken: ["awaken", "awakens"],
      // R5865551: a Heroic card labels its dearer version "Mighty (+N):", which bolds as Heroic.
      Heroic: ["Mighty"],
      // R7760020: §6.1's "When Disenchanted" answer, which bolds as Disenchant where a card prints it.
      Disenchant: ["Disenchanted"],
      // #10376: Jlore Jlards' screens and rules write these.
      Glory: ["Glory rewards"],
      "Locked pile": ["Lock a pile"],
      // R8007000: #209 to #213 print "the Vainglorious rank system", "BOOSTED 1 rank" and "their ranks"; their short forms "Ranks apply".
      Rank: ["Ranks", "ranks", "rank"],
    };
    for (const [key, entry] of Object.entries(GLOSSARY)) {
      expect(entry.aliases, key).toEqual(printed[key as GlossaryTermId] ?? []);
    }
  });

  it("R8007000 Rank is a §6.1 glossary term, bold in the spellings #209 to #213 print, with no keyword mark", () => {
    expect(GLOSSARY.Rank.section).toBe("§6.1");
    expect(GLOSSARY.Rank.tip).not.toBe(false);
    // The five Field Spells, both faces: "the Vainglorious rank system", "BOOSTED 1 rank", "their ranks".
    for (const id of ["vainglorious-209", "vainglorious-210", "vainglorious-211", "vainglorious-212", "vainglorious-213"]) {
      for (const face of ["base", "radiant"] as const) {
        expect(termsIn(played(id, face)), `${id} ${face}`).toContain("Rank");
      }
    }
    expect(termsOf(played("vainglorious-211", "radiant")).filter((token) => token.term === "Rank")).toEqual(
      expect.arrayContaining([
        { text: "rank", term: "Rank" },
        { text: "ranks", term: "Rank" },
      ]),
    );
    expect(termsIn("Ranks apply; your Units are BOOSTED 3 ranks.")).toEqual(["Rank"]);
    expect(termsIn("Vainglorious ranks apply.")).toEqual(["Rank"]);
    // A letter after "rank" keeps the compound plain: "lower-ranked", "top-ranked", "Ranked Lobby".
    expect(termsIn("the lower-ranked one, Ranked Lobby, your top-ranked Unit")).toEqual([]);
    // A status, no keyword kind: it has no two-letter mark.
    expect("Rank" in KEYWORD_MARK).toBe(false);
  });

  it("issue #814: a compound trigger's lowercase half tokenizes as its term", () => {
    expect(termsIn("Cry and start of turn: Summon a Right-house defender.")).toEqual(["Cry", "Start of turn"]);
    expect(termsIn("Start of turn and end of turn: Draw a card.")).toEqual(["Start of turn", "End of turn"]);
    expect(termsIn("While Berserk: Start of turn and end of turn: this attacks your hero.")).toEqual([
      "Berserk",
      "Start of turn",
      "End of turn",
    ]);
    // The four catalog faces that print compounds name both terms now.
    for (const [id, face] of [
      ["classic-058", "radiant"],
      ["classicplus-019-5", "base"],
      ["classicplus-070", "base"],
      ["classicplus-070", "radiant"],
    ] as const) {
      const text = played(id, face);
      expect(termsIn(text), `${id} ${face}`).toContain("Start of turn");
    }
  });
});

/* patch v0.2.0 */

/** A catalog face's text as a player reads it: its `{key}`s filled with the printed numbers. */
function played(id: string, face: "base" | "radiant" = "base"): string {
  const card = CATALOG[id];
  if (card === undefined) throw new Error(`the catalog has no ${id}`);
  return fillParams(card, face);
}

const PLAYED_TEXTS: readonly { where: string; text: string }[] = Object.values(CATALOG).flatMap((card) => [
  { where: `${card.id} base`, text: fillParams(card, "base") },
  { where: `${card.id} radiant`, text: fillParams(card, "radiant") },
]);

describe("R512: the tokenizer finds patch v0.2.0's terms in the catalog's own texts", () => {
  it("R384 Activate, Activate 2 and Activate ♾️ are one term each, with the colon; a trap's \"Activates when\" is not", () => {
    expect(termsOf(played("classic-007"))).toContainEqual({ text: "Activate:", term: "Activate" });
    expect(termsOf(played("classicplus-076-1", "radiant"))).toContainEqual({ text: "Activate 2:", term: "Activate" });
    expect(termsOf(played("classic-015"))).toContainEqual({ text: "Activate ♾️:", term: "Activate" });
    expect(termsOf("Activate ♾: deal 1")).toEqual([{ text: "Activate ♾:", term: "Activate" }]);
    expect(termsIn(played("classic-010"))).not.toContain("Activate");
    expect(termsIn("Once this has activated: draw 1")).not.toContain("Activate");
  });

  it("R512 each new verb is found where a card prints it", () => {
    const cases: readonly (readonly [GlossaryTermId, string, "base" | "radiant", string])[] = [
      ["Counter", "classic-017", "base", "Counter"],
      ["Steal", "classic-032", "base", "Steal"],
      ["Unlock", "classicplus-077", "base", "Unlock"],
      ["Flicker", "classic-014", "radiant", "Flicker"],
      ["Nerf", "classicplus-008", "base", "Nerf"],
      ["Buff", "classicplus-071", "base", "Buff"],
      ["Plague Counter", "classic-039", "base", "Plague Counters"],
      ["Set health", "classic-029", "base", "Set health"],
      ["Redirect", "meditative-064", "base", "Redirect"],
      ["Trigger a Cry", "classic-054", "base", "Trigger a Cry"],
      // R1174000: M+ #24 Bob prints the verb on both faces; no card prints the status Frozen.
      ["Freeze", "meditativeplus-024", "base", "Freeze"],
      ["Freeze", "meditativeplus-024", "radiant", "Freeze"],
    ];
    for (const [term, id, face, spelling] of cases) {
      // As for any term, a number right after it is taken with it ("Nerf 4 random cards").
      const found = termsOf(played(id, face)).filter((entry) => entry.term === term);
      expect(found.length, `${id} ${face}`).toBeGreaterThan(0);
      expect(found.some((entry) => entry.text === spelling || entry.text.startsWith(`${spelling} `)), `${id} ${face}: ${spelling}`).toBe(true);
    }
  });

  it("R512 each new status, and the v0.2.0 keyword kinds, are found where a card prints them", () => {
    // R3551003 (and R5721000): Jlockeed's J15 Fighter, the one card that printed Can't be attacked,
    // prints Evasive in its place, with no other trace of the old words.
    expect(termsIn(played("classicplus-051"))).toContain("Evasive");
    expect(played("classicplus-051")).not.toContain("Can't be attacked");
    expect(termsIn(played("classicplus-019-1"))).toContain("Only Units in this lane can attack this");
    expect(termsIn(played("classicplus-019-1", "radiant"))).toContain("Immune to Spells");
    expect(termsOf(played("classicplus-019-5"))).toContainEqual({ text: "Berserk:", term: "Berserk" });
    expect(termsIn(played("classicplus-019-2"))).toContain("Berserk");
    expect(termsOf(played("classicplus-074"))).toContainEqual({ text: "Brittle 2", term: "Brittle" });
    expect(termsIn(played("classicplus-038"))).toContain("Spell Damage");
    expect(termsIn(played("classic-005"))).toContain("Animated");
    expect(termsIn(played("classicplus-012-8"))).toContain("Animated on your turn");
    // Aliases are empty: SPEC's "Cannot" is plain words without the alias.
    expect(termsOf("Cannot be in Defense Position.")).toEqual([]);
  });

  it("R692 Bounce is a glossary term wherever a card prints it, \"Bounced\" included", () => {
    expect(termsOf(played("core-017"))).toContainEqual({ text: "Bounce", term: "Bounce" });
    expect(termsOf(played("classic-022", "radiant"))).toContainEqual({ text: "Bounce 3", term: "Bounce" });
    expect(termsOf(played("core-052", "radiant"))).toContainEqual({ text: "Bounced", term: "Bounce" });
    expect(termsIn("bounce all units")).toEqual([]);
  });

  it("R512 matching stays case-sensitive: \"can't attack or be attacked\" is plain words, and since R910000 a lower-case \"steal it\" bolds", () => {
    expect(termsIn("you may Tribute this to steal it")).toEqual(["Tribute", "Steal"]);
    expect(termsIn("That Unit can't attack or be attacked")).toEqual([]);
    expect(termsIn("This can't go Berserk.")).toEqual(["Berserk"]);
  });

  it("R512 R3941000 every new term has at least one catalog text that prints it", () => {
    // The Stinkyscape set's faces (#1884) print Frozen and Dormant (R1839000), where M+ #24 Bob (#1185)
    // prints only the verb, Freeze.
    const fresh: readonly GlossaryTermId[] = [
      ...STATUSES,
      "Activate",
      "Counter",
      "Steal",
      "Unlock",
      "Flicker",
      "Nerf",
      "Buff",
      "Plague Counter",
      "Set health",
      "Redirect",
      "Trigger a Cry",
    ];
    const found = new Set(PLAYED_TEXTS.flatMap(({ text }) => termsIn(text)));
    for (const term of fresh) expect(found.has(term), term).toBe(true);
  });

  it("R512 tokens stay lossless over every text a player reads, numbers filled in", () => {
    for (const { where, text } of PLAYED_TEXTS) {
      expect(joined(text), where).toBe(text);
    }
  });
});

describe("R2657000: Can't Defend, the keyword that took over from the status Can't be in Defense Position", () => {
  it("R2657000 Can't Defend is a §6.1 keyword with its own mark, bold on the keyword line of every card that printed the status", () => {
    const entry = GLOSSARY["Can't Defend"];
    expect(entry.section).toBe("§6.1");
    expect(entry.rule).toBe("Never in Defense Position");
    expect(entry.aliases).toEqual([]);
    expect(rowOf(entry)).toBe("Can't Defend");
    expect(KEYWORD_MARK["Can't Defend"]).toBe("CD");
    expect(KEYWORD_KINDS).toContain("Can't Defend");
    // Top Loser, both faces, and Spikey Pillow print it on their keyword lines (Top Loser's Armor 2 went with
    // issue #4665).
    expect(termsOf(played("classicplus-019-1"))).toEqual(expect.arrayContaining([{ text: "Can't Defend", term: "Can't Defend" }]));
    expect(termsIn(played("classicplus-019-1", "radiant"))).toEqual(expect.arrayContaining(["Immune to Spells", "Can't Defend"]));
    expect(termsIn(played("core-065-1"))).toEqual(expect.arrayContaining(["Can't Defend", "Aura"]));
    // Jlockeed's J15 Fighter printed it again on both faces from #3042 (part 5 of #3000) until R3551003 gave it
    // Evasive, which implies Can't Defend (R3543002), alone.
    for (const face of ["base", "radiant"] as const) {
      expect(termsIn(played("classicplus-051", face))).toContain("Evasive");
      expect(termsIn(played("classicplus-051", face))).not.toContain("Can't Defend");
    }
  });

  it("R2657000 the status's spellings are plain words now, and Warp Disruptor's aura stays plain words", () => {
    expect(termsOf("Can't be in Defense Position.")).toEqual([]);
    expect(termsOf("Cannot be in Defense Position.")).toEqual([]);
    expect(termsIn(played("stinkyscape-023"))).not.toContain("Can't Defend");
    expect(played("stinkyscape-023")).toContain("Units can't be in Defense Position");
    // No catalog face prints the old status.
    expect(PLAYED_TEXTS.filter(({ text }) => text.includes("Can't be in Defense Position"))).toEqual([]);
  });
});

describe("R1384: the glossary's rows for the Meditative cards' words", () => {
  it("R1384 Exile and Mark in a hand are found where a Meditative card prints them", () => {
    const cases: readonly (readonly [GlossaryTermId, string, "base" | "radiant", string])[] = [
      // Meditative #48 Tranquility: "… Exile this." (#78 Occidentless Mandate Destroys since issue #4154).
      ["Exile", "meditative-048", "base", "Exile"],
      ["Mark in a hand", "meditative-076", "base", "Mark"],
      ["Mark in a hand", "meditative-076", "radiant", "Mark"],
      ["Unlock", "meditative-027", "base", "Unlock"],
      ["Lock", "meditative-027", "radiant", "Lock"],
    ];
    for (const [term, id, face, spelling] of cases) {
      const found = termsOf(played(id, face)).filter((entry) => entry.term === term);
      expect(found.length, `${id} ${face}`).toBeGreaterThan(0);
      expect(found.some((entry) => entry.text === spelling || entry.text.startsWith(`${spelling} `)), `${id} ${face}: ${spelling}`).toBe(true);
    }
  });

  it("R1384 the rows say what §6.3 says, in a player's words", () => {
    expect(GLOSSARY.Exile.section).toBe("§6.3");
    expect(GLOSSARY.Exile.rule).toContain("no Death");
    expect(GLOSSARY["Mark in a hand"].rule).toContain("hand");
    // Meditative #79 sets the hand size for the rest of the game (§2.4, R1143), in plain words.
    expect(termsIn("your hand size is 12")).toEqual([]);
    expect(termsIn("Hand size 12")).toEqual([]);
  });

  it("R1384 Lucky's row says what §6.1's does: a coin flip is a luck-based roll, and Lucky given to a card adds", () => {
    expect(GLOSSARY.Lucky.rule).toContain("keep the best");
    expect(GLOSSARY.Lucky.rule).toContain("coin flip");
    expect(GLOSSARY.Lucky.rule).toContain("heads");
    expect(GLOSSARY.Lucky.rule).toContain("given");
    // Meditative #101 gives Lucky and #36 prints it: both find the row.
    expect(termsIn(played("meditative-101"))).toContain("Lucky");
    expect(termsIn(played("meditative-036", "radiant"))).toContain("Lucky");
  });

  it("R1384 Grant tag is rules vocabulary: no glossary row, and no card text prints the row's name", () => {
    expect(Object.keys(GLOSSARY)).not.toContain("Grant tag");
    expect(PLAYED_TEXTS.filter(({ text }) => text.includes("Grant tag"))).toEqual([]);
  });
});

describe("R910000: a trigger or verb bolds wherever a card uses it, in every case and inflection", () => {
  function termRanges(text: string): { start: number; end: number; term: GlossaryTermId }[] {
    const ranges: { start: number; end: number; term: GlossaryTermId }[] = [];
    let at = 0;
    for (const token of tokenizeRules(text)) {
      if (token.kind === "term") ranges.push({ start: at, end: at + token.text.length, term: token.term });
      at += token.text.length;
    }
    return ranges;
  }

  function plainRanges(text: string): { start: number; end: number }[] {
    return PLAIN_SPELLINGS.flatMap((spelling) => {
      const ranges: { start: number; end: number }[] = [];
      for (let at = text.indexOf(spelling); at >= 0; at = text.indexOf(spelling, at + 1)) {
        ranges.push({ start: at, end: at + spelling.length });
      }
      return ranges;
    });
  }

  /** Any spelling of the entry with either case of its first letter and an inflection: "exiled", "Tributes". */
  function stemOf(spelling: string): RegExp {
    const first = spelling.charAt(0);
    const rest = spelling.slice(1).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    return new RegExp(`(?<![A-Za-z0-9])[${first.toUpperCase()}${first.toLowerCase()}]${rest}(?:s|es|d|ed|n|ing)?(?![A-Za-z0-9])`, "g");
  }

  it("R910000 the words #814 named bold mid-sentence, and the exile pile stays plain", () => {
    const cases: readonly (readonly [GlossaryTermId, string, "base" | "radiant", string])[] = [
      ["Steal", "core-050", "radiant", "steal"],
      ["Steal", "meditative-076", "base", "steal"],
      ["Exile", "classic-078", "base", "exile"],
      ["Exile", "classic-050", "base", "exiled"],
      ["Exile", "core-093", "base", "exiles"],
      ["Fuse", "classicplus-033", "base", "fused"],
      ["Transform", "core-041", "base", "transform"],
      ["Transform", "classicplus-073-1", "base", "transforms"],
      ["Lock", "vainglorious-126", "base", "Locked"],
      ["Tribute", "core-055", "base", "Tributes"],
      ["Tribute", "vainglorious-070", "base", "Tributed"],
      ["Buff", "meditative-084", "base", "Buffs"],
      ["Nerf", "meditative-084", "base", "Nerfs"],
      ["Redirect", "meditative-092", "base", "redirected"],
      ["Bounce", "meditative-095", "base", "bounced"],
      ["Mark in a hand", "meditative-076", "base", "marked"],
    ];
    for (const [term, id, face, spelling] of cases) {
      expect(termsOf(played(id, face)), `${id} ${face}`).toContainEqual({ text: spelling, term });
    }
    // The exile pile reads like the verb and stays plain words, as Deck and Graveyard do.
    for (const id of ["classic-001", "classic-019", "core-070"]) expect(termsIn(played(id)), id).not.toContain("Exile");
    expect(termsOf("Draw 1 for each card in your exile. Then exile the bottom card of your deck.")).toEqual([
      { text: "exile", term: "Exile" },
    ]);
    // Corpse Plantation's "counter" is one of its Plague Counters, not the verb.
    expect(termsIn(played("classic-074"))).not.toContain("Counter");
  });

  it("R910000 every trigger and verb a card prints bolds as a term, unless it is a plain spelling", () => {
    const entries = Object.values(GLOSSARY).filter((entry) => entry.section !== "§6.1");
    const unbolded: string[] = [];
    for (const { where, text } of PLAYED_TEXTS) {
      const covered = [...termRanges(text), ...plainRanges(text)];
      for (const entry of entries) {
        for (const spelling of [entry.label, ...entry.aliases]) {
          for (const match of text.matchAll(stemOf(spelling))) {
            const start = match.index;
            const end = start + match[0].length;
            if (!covered.some((range) => range.start <= start && end <= range.end)) unbolded.push(`${where}: "${match[0]}"`);
          }
        }
      }
    }
    expect([...new Set(unbolded)]).toEqual([]);
  });

  it("R910000 every alias it adds and every plain spelling is one a card prints, and a plain spelling prints plain", () => {
    const added = ["Tributes", "Tributed", "fuse", "fused", "transform", "transforms", "Locked", "steal", "bounced", "Nerfs", "Buffs", "redirected", "exile", "exiles", "exiled", "marked"];
    for (const spelling of [...added, ...PLAIN_SPELLINGS]) {
      expect(PLAYED_TEXTS.some(({ text }) => text.includes(spelling)), spelling).toBe(true);
    }
    for (const spelling of PLAIN_SPELLINGS) expect(termsOf(spelling), spelling).toEqual([]);
    // R10101000: Playtester's Books, in the plural no reference links.
    expect(termsIn("Add 2 Books of Buff or 2 Books of Nerf to your hand.")).toEqual([]);
  });

  it("R910000 a §6.1 keyword bolds as the keyword a card has, and a verb spelled like it stays plain", () => {
    expect(termsIn("Stack, Taunt")).toEqual(["Stack", "Taunt"]);
    expect(termsIn("The first Unit you stack onto this is fused into it.")).toEqual(["Fuse"]);
    // The §6.3 rows kept rules-only stay plain, as Hearthstone prints them.
    expect(termsIn("Summon a Unit. Draw 2. Discard 1. Destroy a Trap. Deal 3 damage.")).toEqual([]);
  });
});

describe("R5865551: Heroic and Cast on Discard are terms, and Heroic Power is no Heroic", () => {
  it("R5865551 Heroic bolds with its Mighty label, Cast on Discard bolds, and #98 Heroic Power's name stays plain", () => {
    expect(GLOSSARY.Heroic.section).toBe("§6.3");
    expect(GLOSSARY.Heroic.aliases).toEqual(["Mighty"]);
    expect(GLOSSARY["Cast on Discard"].section).toBe("§6.2");
    expect(termsOf("Heroic\nMighty (+2): Draw 2.")).toEqual([
      { text: "Heroic", term: "Heroic" },
      { text: "Mighty", term: "Heroic" },
    ]);
    expect(termsOf("Cast on Discard: Draw 4.")).toEqual([{ text: "Cast on Discard:", term: "Cast on Discard" }]);
    expect(termsIn("Heroic Power")).toEqual([]);
    expect(termsIn("Add a random Heroic card and a Heroic Power to your hand.")).toEqual(["Heroic"]);
    // Cast on draw keeps its own term beside the new one.
    expect(termsIn("Cast on draw. Cast on Discard.")).toEqual(["Cast on draw", "Cast on Discard"]);
  });
});

describe("R1081000: a Flying Unit may stand in the backrow", () => {
  it("R1081000 Flying's rule names the backrow placement", () => {
    expect(GLOSSARY.Flying.section).toBe("§6.1");
    expect(GLOSSARY.Flying.rule).toContain("your backrow");
  });
});

describe("R1045000: K-Pop Fanatic Allures the enemy permanent it chooses", () => {
  it("R1045000 both faces of K-Pop Fanatic print Allure, which bolds as the §6.3 verb, and Allure's row names every permanent", () => {
    for (const face of ["base", "radiant"] as const) {
      expect(termsOf(played("core-050", face)), `core-050 ${face}`).toContainEqual({ text: "Allure", term: "Allure" });
    }
    expect(GLOSSARY.Allure.section).toBe("§6.3");
    expect(GLOSSARY.Allure.rule).toContain("permanents");
    // Jade Beauty keeps Allure-ing Units only, as it prints.
    expect(played("meditative-039-5")).toContain("Allure all enemy Units.");
  });
});

describe("R1839000: Dormant, When this awakens and Awaken", () => {
  it("R1839000 R1839002 Dormant is a §6.1 status, When this awakens a §6.2 trigger and Awaken a §6.3 verb, each bold where a card prints it", () => {
    expect(GLOSSARY.Dormant.section).toBe("§6.1");
    expect(GLOSSARY["When this awakens"].section).toBe("§6.2");
    expect(GLOSSARY.Awaken.section).toBe("§6.3");
    expect(termsIn("Dormant for 2 turns. When this awakens, deal 3 damage.")).toEqual(["Dormant", "When this awakens"]);
    expect(termsIn("Activate: Awaken this.")).toEqual(["Activate", "Awaken"]);
    // A card under a Stack pile's top is buried to a player: plain words, never the keyword.
    expect(termsIn("the dormant cards beneath it")).toEqual([]);
  });
});

describe("R1852000: Starship Piece, Starship, When launched and Launch", () => {
  it("R1852000 R1852003 Starship Piece and Starship are §6.1 keywords, When launched a §6.2 trigger and Launch a §6.3 verb, each bold where a card prints it", () => {
    expect(GLOSSARY["Starship Piece"].section).toBe("§6.1");
    expect(GLOSSARY.Starship.section).toBe("§6.1");
    expect(GLOSSARY["When launched"].section).toBe("§6.2");
    expect(GLOSSARY.Launch.section).toBe("§6.3");
    expect(termsIn("Starship Piece. When launched, gain 2 random Combat Keywords.")).toEqual(["Starship Piece", "When launched"]);
    expect(termsIn("If you are building a ship, Launch it.")).toEqual(["Launch"]);
    expect(termsIn("Draw 2 Starship Pieces.")).toEqual(["Starship Piece"]);
  });
});

describe("R1174000: Freeze and Frozen", () => {
  it("R1174000 Freeze is a §6.3 verb that bolds as it is inflected, and Frozen a §6.1 status", () => {
    expect(GLOSSARY.Freeze.section).toBe("§6.3");
    expect(GLOSSARY.Frozen.section).toBe("§6.1");
    expect(termsIn("Freeze every enemy Unit.")).toEqual(["Freeze"]);
    expect(termsIn("Cry: freeze a Unit. It freezes, and a Frozen Unit thaws later.")).toEqual(["Cry", "Freeze", "Frozen"]);
    // Matching is whole words and case-sensitive.
    expect(termsIn("A freezer, frozen solid.")).toEqual([]);
  });
});
