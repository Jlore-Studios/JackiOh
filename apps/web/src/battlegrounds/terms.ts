// What a word on a Battlegrounds card means (R9945000), in this mode's own words. Every term its cards use is in `TERMS`,
// and one that says "as the card game" was read against this mode's rules and means the same here.

import type { BgTribe } from "@jackioh/run";

import { readerComma, readerTerms } from "../cards/chinese.ts";
import type { FaceModel } from "../cards/model.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { GlossaryEntry } from "../wire/generated/GlossaryEntry.ts";
import type { Span } from "../wire/generated/Span.ts";
import { bgConstants, type BgCardEntry } from "./content.ts";

const AS_THE_CARD_GAME = "as the card game";

type Meaning = typeof AS_THE_CARD_GAME | (() => string);

/** A keyword, a term or a type, in the reader's language. */
export function termWord(id: string): string {
  const words = readerTerms();
  const types: Partial<Record<string, string>> | undefined = words?.types;
  return words?.glossary[id]?.label ?? types?.[id] ?? t(id);
}

const pieces = (): string => formatNumber(bgConstants().starshipPieces);

const lostTurn = (): string => t("Its next turn to attack only thaws it");

/** By the glossary's id. */
export const TERMS: Readonly<Record<string, Meaning>> = {
  Taunt: AS_THE_CARD_GAME,
  "First Strike": AS_THE_CARD_GAME,
  Ranged: AS_THE_CARD_GAME,
  Poisonous: AS_THE_CARD_GAME,
  Reborn: AS_THE_CARD_GAME,
  "Divine Shield": AS_THE_CARD_GAME,
  Windfury: AS_THE_CARD_GAME,
  Cleave: AS_THE_CARD_GAME,
  Armor: AS_THE_CARD_GAME,
  Crit: AS_THE_CARD_GAME,
  "Can't attack": AS_THE_CARD_GAME,
  Aura: AS_THE_CARD_GAME,
  Buff: AS_THE_CARD_GAME,
  Transform: AS_THE_CARD_GAME,
  Redirect: AS_THE_CARD_GAME,
  "Trigger a Cry": AS_THE_CARD_GAME,
  Crater: AS_THE_CARD_GAME,
  Charge: () => t("Attacks at the start of combat"),
  Flying: () => t("Only Units with Flying or Ranged can attack it, until nothing else is left to attack. It can stand in your backrow too"),
  Flexible: () => t("It can stand in your backrow, in a slot a Trap would take, and fights from there. The backrow takes {units} Units at a time", { units: formatNumber(bgConstants().backrowUnits) }),
  "Immune to Spells": () => t("In a fight, Spells can't target it or affect it"),
  "Combat keyword": () =>
    t("A keyword Units fight with: {keywords}", { keywords: bgConstants().combatKeywords.map(termWord).join(readerComma()) }),
  Cry: () => t("When you play this from your hand. Never in a fight"),
  Death: () => t("When this dies in a fight"),
  "Start of turn": () => t("When the shop opens"),
  "End of turn": () => t("When the shop closes"),
  Dormant: () => t("Takes up its lane but stays out of fights until its rounds are over"),
  Equip: () => t("Play it onto one of your Units to join it for good, or onto an empty lane as a Unit of its own"),
  Radiant: () =>
    t("A card's strongest form, a Unit with {factor} times its Attack and Health. {copies} copies of a Unit make one", {
      factor: formatNumber(bgConstants().radiantFactor),
      copies: formatNumber(bgConstants().fuseCopies),
    }),
  Vanilla: () => t("Its text is gone. It keeps its Attack, Health and tribes, and all it gained"),
  "Starship Piece": () =>
    t("You need {pieces}. Those that die in a fight wait together. Once your last Unit is gone, {pieces} or more launch as your Starship, with half of each one's Attack and Health", {
      pieces: pieces(),
    }),
  Starship: () => t("One Unit made of your Starship Pieces that died in the fight, with Flying and Ranged"),
  Launch: () => t("Your Starship joins the fight"),
  "When launched": () => t("When the Starship this is part of joins the fight"),
  Freeze: lostTurn,
  Frozen: lostTurn,
  Burn: () => t("After its side's next turn to attack, it takes that much damage and the Burn is gone"),
  Exile: () => t("Out of the fight with no Death, and nothing brings it back until the fight is over"),
  Steal: () => t("It fights for you until the fight is over"),
  Tribute: () => t("That Unit leaves your board for good"),
  Stack: () => t("A Unit under another in its lane stays out of the fight until the one over it is gone"),
  Fuse: () => t("One Unit joins another, which gains its Attack, Health and keywords"),
  Discover: () => t("Pick 1 of {options}", { options: formatNumber(bgConstants().findOptions) }),
};

/** Words of the card game that are only part of a name here, as in Rush Token (R9944000, R9968000). */
const NO_TERMS: ReadonlySet<string> = new Set(["Deft", "Evasive", "Frenzy", "Immutable", "Lifesteal", "Pierce", "Rush", "Trample"]);

/** What the card game has no term for. How to Play lists them too. */
const OWN: Readonly<Record<string, () => string>> = {
  "Start of combat": () => t("When the fight starts, before any Unit attacks"),
  Trap: () => t("Goes face down in your backrow for your next fight, even if nothing sets it off"),
  "Field Trap": () => t("Goes in your backrow until you replace it. It springs once in a fight and is set again for the next"),
  "Field Spell": () => t("Goes in your backrow until you replace it"),
  Token: () => t("Other cards make it. No shop has it"),
};

/** What each tribe is about. */
export const TRIBES: Readonly<Record<BgTribe, () => string>> = {
  Human: () => t("They make each other stronger, and hold the line with Taunt and Divine Shield"),
  Felinor: () => t("Small cats that leave more cats behind when they die"),
  Plagiarized: () => t("Machines that start weak, grow in every shop and copy what your opponent has"),
  Fleet: () => t("Ships and the parts of one: {pieces} Starship Pieces make a Starship", { pieces: pieces() }),
  Beast: () => t("Hunters that attack early and grow with each attack and kill"),
  All: () => t("Counts as every tribe"),
};

const SECTION = "§18.3";

function entryOf(id: string, label: string, rule: string): GlossaryEntry {
  return { id, label, rule, section: SECTION, tip: true };
}

const TYPE_TERM = { trap: "Trap", fieldTrap: "Field Trap", fieldSpell: "Field Spell" } as const;

/** Those of `OWN` a card's words or its kind call for. Its words are matched in English, whatever the reader's language. */
function ownTerms({ kind, entry }: BgCardEntry, { radiant, vanilla }: FaceModel): string[] {
  const printed = kind === "spell" || !radiant ? entry.text : entry.radiantText;
  const words = vanilla ? "" : printed;
  return [
    ...(kind === "backrow" ? [TYPE_TERM[entry.kind]] : []),
    ...(words.includes("Start of combat") ? ["Start of combat"] : []),
    ...((kind !== "backrow" && entry.token === true) || /\bTokens?\b/u.test(words) ? ["Token"] : []),
  ];
}

function inMode(entry: GlossaryEntry): GlossaryEntry {
  const meaning = TERMS[entry.id];
  return meaning === undefined || meaning === AS_THE_CARD_GAME ? entry : { ...entry, rule: meaning() };
}

function isEntry(value: object): value is GlossaryEntry {
  return "id" in value && "rule" in value && "tip" in value;
}

/** An item of a list as this mode has it: a word that is no term is plain, and is explained nowhere. */
function listed(item: unknown): unknown[] {
  if (typeof item !== "object" || item === null) return [item];
  if (isEntry(item) && NO_TERMS.has(item.id)) return [];
  const span = item as Partial<Span>;
  if (span.kind === "keyword" && span.entry !== undefined && NO_TERMS.has(span.entry.id)) return (span.children ?? []).map(reworded);
  return [reworded(item)];
}

/** `value` with this mode's meaning in each term it holds: a tooltip reads the one in the text. */
function reworded<T>(value: T): T {
  if (Array.isArray(value)) return value.flatMap(listed) as T;
  if (typeof value !== "object" || value === null) return value;
  if (isEntry(value)) return inMode(value) as T;
  return Object.fromEntries(Object.entries(value).map(([key, held]) => [key, reworded(held)])) as T;
}

/** `face` with its terms as this mode has them, and what only this mode has a word for, its tribes last. */
export function withModeTerms(face: FaceModel, found: BgCardEntry): FaceModel {
  const made = reworded(face);
  const own = ownTerms(found, face).flatMap((id) => {
    const rule = OWN[id];
    return rule === undefined ? [] : [entryOf(id, termWord(id), rule())];
  });
  const tribes = made.tagChips.map(({ tag, full }) => entryOf(tag, full, TRIBES[tag as BgTribe]()));
  return { ...made, glossary: [...made.glossary, ...own, ...tribes] };
}

export type Explained = { id: string; label: string; rule: string };

/** The meanings that are this mode's own, for How to Play. */
export function modeWords(): Explained[] {
  const own = Object.entries({ ...OWN, ...TERMS }).flatMap(([id, meaning]) =>
    meaning === AS_THE_CARD_GAME ? [] : [{ id, label: termWord(id), rule: meaning() }],
  );
  return own.sort((a, b) => a.label.localeCompare(b.label));
}
