// What a word on a Battlegrounds card means (R9945000, R9964000), in this mode's own words, for a player who never saw the
// card game. Every term its cards use is in `TERMS`.

import type { BgTribe } from "@jackioh/run";

import { readerComma, readerTerms } from "../cards/chinese.ts";
import type { FaceModel } from "../cards/model.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { GlossaryEntry } from "../wire/generated/GlossaryEntry.ts";
import type { Span } from "../wire/generated/Span.ts";
import { bgConstants, type BgCardEntry } from "./content.ts";

/** A keyword, a term or a type, in the reader's language. */
export function termWord(id: string): string {
  const words = readerTerms();
  const types: Partial<Record<string, string>> | undefined = words?.types;
  return words?.glossary[id]?.label ?? types?.[id] ?? t(id);
}

const pieces = (): string => formatNumber(bgConstants().starshipPieces);

const missed = (): string => t("It misses its next attack");

/** By the glossary's id. */
export const TERMS: Readonly<Record<string, () => string>> = {
  Taunt: () => t("Enemies must attack it first"),
  Ranged: () => t("Takes no damage back when it attacks, unless its target is Ranged"),
  Poisonous: () => t("Destroys any Unit it damages"),
  Cleave: () => t("Its attack also hits the Units adjacent to its target"),
  "Can't attack": () => t("It never attacks"),
  Buff: () => t("It gains Attack and Health"),
  Transform: () => t("It becomes another Unit and loses all it had"),
  "Trigger a Cry": () => t("Its Cry happens again"),
  "First Strike": () => t("When it attacks, it hits first. A Unit that dies to it doesn't hit back"),
  Reborn: () => t("The first time it dies, it comes back with 1 Health"),
  "Divine Shield": () => t("The first hit does no damage to it"),
  Windfury: () => t("Attacks twice in a row"),
  Armor: () => t("Each hit does that much less damage to it"),
  Crit: () => t("The chance that a hit does double damage. It grows with each hit that doesn't"),
  Charge: () => t("Attacks at the start of combat"),
  Flying: () => t("Only Units with Flying or Ranged can attack it, until nothing else is left to attack. It can also stand in your backrow"),
  Flexible: () => t("It can also stand in your backrow, where {units} Units fit at most", { units: formatNumber(bgConstants().backrowUnits) }),
  "Combat keyword": () =>
    t("A keyword Units fight with: {keywords}", { keywords: bgConstants().combatKeywords.map(termWord).join(readerComma()) }),
  Cry: () => t("When you play this from your hand. Never in a fight"),
  Death: () => t("When this dies in a fight"),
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
  Freeze: missed,
  Frozen: missed,
  Burn: () => t("After its side next attacks, it takes that much damage"),
  Steal: () => t("It fights for you until the fight is over"),
  Stack: () => t("A Unit under another in its lane stays out of the fight until the one over it is gone"),
  Fuse: () => t("One Unit joins another, which gains its Attack, Health and keywords"),
  Discover: () =>
    t("Pick 1 of {options} for your hand. None is above your tavern's tier, unless the card says so", { options: formatNumber(bgConstants().findOptions) }),
};

/** Words of the card game that are only part of a name here, as in Rush Token (R9944000, R9968000). */
const NO_TERMS: ReadonlySet<string> = new Set(["Deft", "Evasive", "Frenzy", "Immutable", "Lifesteal", "Pierce", "Rush", "Trample"]);

/** What the card game has no term for. How to Play lists them too. */
const OWN: Readonly<Record<string, () => string>> = {
  "Start of combat": () => t("When the fight starts, before any Unit attacks"),
  "Start of shop": () => t("When the shop opens"),
  "End of shop": () => t("When the shop closes"),
  Plain: () => t("As the shop sells it: not Radiant, and without what it gained"),
  Eat: () => t("That Unit leaves your board for good"),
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

/** The Fleet beside a Starship Piece's own meaning, which says the rest (#10354). */
const FLEET_OF_PIECES = (): string => t("Ships, many of them parts of a Starship");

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
    ...["Start of combat", "Start of shop", "End of shop"].filter((term) => words.includes(term)),
    ...(/\bplain\b/u.test(words) ? ["Plain"] : []),
    ...(/\bEat\b/u.test(words) ? ["Eat"] : []),
    ...((kind !== "backrow" && entry.token === true) || /\bTokens?\b/u.test(words) ? ["Token"] : []),
  ];
}

function inMode(entry: GlossaryEntry): GlossaryEntry {
  const meaning = TERMS[entry.id];
  return meaning === undefined ? entry : { ...entry, rule: meaning() };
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

/** `face` with its terms as this mode has them, and what only this mode has a word for, the cards it names, its tribes last. */
export function withModeTerms(face: FaceModel, found: BgCardEntry, named: readonly Explained[]): FaceModel {
  const made = reworded(face);
  const own = ownTerms(found, face).flatMap((id) => {
    const rule = OWN[id];
    return rule === undefined ? [] : [entryOf(id, termWord(id), rule())];
  });
  const cards = named.map(({ id, label, rule }) => entryOf(id, label, rule));
  const piece = made.glossary.some(({ id }) => id === "Starship Piece");
  const tribes = made.tagChips.map(({ tag, full }) => entryOf(tag, full, (piece && tag === "Fleet" ? FLEET_OF_PIECES : TRIBES[tag as BgTribe])()));
  return { ...made, glossary: [...made.glossary, ...own, ...cards, ...tribes] };
}

export type Explained = { id: string; label: string; rule: string };

/** Terms no card of the mode prints and no Unit's state is called: a fight's board may still explain one. */
const UNPRINTED: ReadonlySet<string> = new Set(["Buff", "Frozen", "Stack", "Trigger a Cry", "When launched"]);

/** Every meaning a player meets, for How to Play. */
export function modeWords(): Explained[] {
  const met = Object.entries({ ...OWN, ...TERMS }).filter(([id]) => !UNPRINTED.has(id));
  const own = met.map(([id, meaning]) => ({ id, label: termWord(id), rule: meaning() }));
  return own.sort((a, b) => a.label.localeCompare(b.label));
}
