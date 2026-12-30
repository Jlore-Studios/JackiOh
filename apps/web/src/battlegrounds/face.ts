// A Battlegrounds card's face (R9260002): its catalog card's art and frame, with its entry's tier, stats, words and
// tribes. The face model is given a definition made from the entry, so everything it works out (the glossary, what a
// Radiant face changes, the keywords gained) is worked out from the words the face prints.

import { CATALOG } from "@jackioh/cards";
import type { BgCardView, BgTribe } from "@jackioh/run";
import type { CardDef, Keyword } from "@jackioh/shared";

import { readerComma, readerName, readerTerms } from "../cards/chinese.ts";
import { faceModel, type FaceModel } from "../cards/model.ts";
import { infoOfDef, type CardInfo, type CardLookup } from "../game/catalog.ts";
import { currentCatalogLookup } from "../game/currentCatalog.ts";
import { formatNumber, getLocale, t, type Locale } from "../i18n/i18n.ts";
import { bgConstants, bgContent, bgEntry, entryOfDef, type BgCardEntry } from "./content.ts";
import { termWord, withModeTerms, type Explained } from "./terms.ts";
import "./tierGem.css";

/** What a face reads of a card: a view's, or an entry's alone. */
export type BgFaceCard = Pick<BgCardView, "id" | "radiant"> & Partial<Pick<BgCardView, "attack" | "health" | "keywords" | "dormant" | "vanilla" | "eaten" | "tribes" | "worn" | "grown" | "will">>;

/** The words of the tribe on a card, in the reader's language. */
export function tribeWord(tribe: BgTribe): string {
  return (readerTerms()?.tags as Partial<Record<string, string>> | undefined)?.[tribe] ?? t(tribe);
}

/** An entry's name in the reader's language: its card's own where they share it, else the dictionary's. */
export function entryName(entry: { name: string; def?: string }): string {
  const def = entry.def === undefined ? undefined : CATALOG[entry.def];
  return def !== undefined && def.name === entry.name ? readerName(def) : t(entry.name);
}

/** An entry's words without the keywords it adds to its card, which stand on its first line, one of keywords (`with_keywords`, content.rs), and those. */
export function withoutAdded(text: string, extra: readonly Keyword[] = []): { text: string; added: string[] } {
  const [first = "", ...more] = text.split("\n");
  const added = extra.map(({ kind }): string => kind).filter((kind) => first.split(", ").includes(kind));
  if (added.length === 0) return { text, added };
  const listed = first.split(", ").filter((kind) => !added.includes(kind));
  return { text: [...(listed.length === 0 ? [] : [listed.join(", ")]), ...more].join("\n"), added };
}

/** An entry's words: those of its card's face that has the same, in whatever language the reader has them, or its own. */
function entryText(def: CardDef, text: string, locale: Locale, extra: readonly Keyword[] = []): string {
  const { text: left, added } = withoutAdded(text, extra);
  if (added.length > 0) {
    const [head = "", ...rest] = entryText(def, left, locale).split("\n");
    const words = added.map(termWord).join(readerComma());
    // As many lines as before: the card's own keywords share the first.
    const shared = left !== "" && left.split("\n").length === text.split("\n").length;
    return (shared ? [`${head}${readerComma()}${words}`, ...rest] : [words, head, ...rest]).filter((line) => line !== "").join("\n");
  }
  const own = (radiant: boolean, language: Locale): string => faceModel({ defId: def.id, def, radiant }, language).text.full;
  const face = text === "" ? undefined : [false, true].find((radiant) => own(radiant, "en") === text);
  if (face !== undefined) return own(face, locale);
  return locale === "en" ? text : t(text);
}

/** The words of an entry's face. */
function textOf(found: BgCardEntry | null, radiant: boolean): string {
  if (found === null) return "";
  return found.kind === "spell" || !radiant ? found.entry.text : found.entry.radiantText;
}

/** R9964000: how a card writes a number that follows its player's tavern, the number apart. */
const PER_TIER = /(\+?\d{1,2}(?:\/\+?\d{1,2})?)(?: \w{1,9})? per tavern tier/u;

/** The Tokens a text names, by their names in English. */
const TOKEN_NAME = /\b[A-Z][a-z]+ Token/gu;

/** R9964001: each card `face` names, by what it is in this mode, since its card in the card game may say something else. */
function named({ mentions }: FaceModel, printed: string): Explained[] {
  // A Unit whose card in the card game names no Token has no mention of the one its words here name.
  const tokens = [...printed.matchAll(TOKEN_NAME)].flatMap(([name]) => Object.values(bgContent().units).find((unit) => unit.name === name)?.def ?? []);
  const extra = [...new Set(tokens)].filter((defId) => !mentions.some((mention) => mention.defId === defId));
  return [...mentions, ...extra.map((defId) => ({ defId, radiant: false }))].flatMap(({ defId, radiant }) => {
    const found = entryOfDef(defId);
    const card = CATALOG[defId];
    if (found === null || card === undefined) return [];
    const { entry, kind } = found;
    const factor = radiant ? bgConstants().radiantFactor : 1;
    const stats = kind === "unit" ? [`${formatNumber(factor * entry.attack)}/${formatNumber(factor * entry.health)}`] : [];
    const words = entryText(card, textOf(found, radiant), getLocale(), kind === "unit" ? entry.extraKeywords : undefined).split("\n");
    const name = entryName(entry);
    return [
      {
        id: `${entry.id}${radiant ? "-radiant" : ""}`,
        label: radiant ? t("Radiant {name}", { name }) : name,
        rule: [...stats, ...words].filter((line) => line !== "").join(" · "),
      },
    ];
  });
}

/** What a Carnivorous Cube ate, as a line under its words (R9253004). */
function withMeal(def: CardDef, meal: BgFaceCard["eaten"]): CardDef {
  const eaten = meal === undefined ? null : bgEntry(meal.id);
  if (eaten === null) return def;
  const name = entryName(eaten.entry);
  const line = meal?.radiant === true ? t("Ate a Radiant {name}.", { name }) : t("Ate {name}.", { name });
  return {
    ...def,
    base: { ...def.base, text: `${def.base.text}\n${line}` },
    radiant: { ...def.radiant, text: `${def.radiant.text}\n${line}` },
  };
}

/** R9965002: what the Starship has for good. */
export const shipWords = ({ attack, health }: { attack: number; health: number }): string =>
  t("Your Starship has +{attack}/+{health}.", { attack: formatNumber(attack), health: formatNumber(health) });

/** R9252000, R9252001, R9254006: what the shop made of a Unit that its stats and keywords do not show, as lines under its words. */
function shopLines(card: BgFaceCard, def: CardDef): string[] {
  const damage = def.params?.find((param) => param.key === "damage");
  const grown = card.grown?.["damage"];
  const tier = card.grown?.["tavernTier"];
  // Read in English, whatever language the reader has: the number is written alike in all of them.
  const each = card.id === undefined ? undefined : textOf(bgEntry(card.id), card.radiant).match(PER_TIER)?.[1];
  const [attack, health] = [card.grown?.["starshipAttack"], card.grown?.["starshipHealth"]];
  const will = card.will === undefined ? undefined : bgEntry(card.will)?.entry;
  const names = (card.worn ?? []).map((id) => bgEntry(id)?.entry).filter((entry) => entry !== undefined).map(entryName);
  return [
    ...(damage === undefined || grown === undefined
      ? []
      : [t("Its damage is now {amount}.", { amount: formatNumber((card.radiant ? damage.radiant : damage.base) + grown) })]),
    // R9947000: what a Field Trap's number per tavern tier comes to.
    ...(each === undefined || tier === undefined
      ? []
      : [t("That is {amount} now.", { amount: each.replace(/\d+/gu, (n) => formatNumber(Number(n) * tier)) })]),
    ...(will === undefined ? [] : [t("Death: Get a {name}.", { name: entryName(will) })]),
    ...(attack === undefined || health === undefined ? [] : [shipWords({ attack, health })]),
    ...(names.length === 0 ? [] : [t("Equipped with {names}.", { names: names.join(readerComma()) })]),
  ];
}

/** The entry as a definition of the card game's shape, both of its faces, `more` under the words of each. */
function defOf(found: BgCardEntry, card: CardDef, locale: Locale, more: readonly string[]): CardDef {
  const { kind, entry } = found;
  const { loc: _loc, params: _params, flavor: _flavor, ...rest } = card;
  const extra = kind === "unit" ? entry.extraKeywords : undefined;
  const wordsOf = (radiant: boolean): string =>
    [entryText(card, textOf(found, radiant), locale, extra), ...more].filter((line) => line !== "").join("\n");
  const words = { base: wordsOf(false), radiant: wordsOf(true) };
  if (kind !== "unit") {
    // Its card's keywords are the entry's only where the entry still names them.
    const keywordsOf = (radiant: boolean): CardDef["base"]["keywords"] => {
      const text = radiant && kind === "backrow" ? entry.radiantText : entry.text;
      return (radiant ? card.radiant : card.base).keywords.filter((keyword) => text.includes(keyword.kind));
    };
    return {
      ...rest,
      id: entry.id,
      name: entryName(entry),
      tags: [],
      base: { ...card.base, keywords: keywordsOf(false), text: words.base },
      radiant: { ...card.radiant, keywords: keywordsOf(true), text: words.radiant },
    };
  }
  const factor = bgConstants().radiantFactor;
  return {
    ...rest,
    id: entry.id,
    name: entryName(entry),
    tags: [],
    base: { ...card.base, attack: entry.attack, health: entry.health, keywords: entry.keywords ?? [], text: words.base },
    radiant: {
      ...card.radiant,
      attack: factor * entry.attack,
      health: factor * entry.health,
      keywords: entry.radiantKeywords ?? [],
      text: words.radiant,
    },
  };
}

/** The keyword of the Units a Starship is made of. */
const PIECE = "Starship Piece";

/** Whether a Unit of the board is one. */
export function isStarshipPiece(card: BgCardView): boolean {
  return bgFace(card)?.keywords.some(({ kind }) => kind === PIECE) === true;
}

/** The five tribes, as `BG_TRIBES` in `crates/run`: covering them is being All (R9946000). */
const FIVE_TRIBES: readonly BgTribe[] = ["Human", "Felinor", "Plagiarized", "Fleet", "Beast"];

/** The face of a card, or null for a Trap its own player may not see. */
export function bgFace(card: BgFaceCard, locale: Locale = getLocale()): FaceModel | null {
  if (card.id === undefined) return null;
  const found = bgEntry(card.id);
  if (found === null) return null;
  const drawn = CATALOG[found.entry.def];
  if (drawn === undefined) return null;
  const def = withMeal(defOf(found, drawn, locale, shopLines(card, drawn)), card.eaten);
  const printed = card.radiant ? def.radiant : def.base;
  const vanilla = card.vanilla === true;
  const live =
    found.kind === "unit" && card.attack !== undefined && card.health !== undefined
      ? {
          live: {
            attack: card.attack,
            health: card.health,
            maxHealth: card.health,
            keywords: [...(vanilla ? [] : printed.keywords), ...(card.keywords ?? [])],
          },
          inPlay: { ...((card.dormant ?? 0) > 0 && { dormant: { turns: card.dormant ?? 0 } }), ...(vanilla && { vanilla }) },
        }
      : {};
  const face = faceModel({ defId: def.id, def, radiant: card.radiant, ...live }, locale);
  return inMode(face, found, drawn.id, { locale, tribes: card.tribes, will: card.will });
}

type Told = { locale: Locale; tribes?: BgFaceCard["tribes"]; will?: BgFaceCard["will"] };

/**
 * R9964001: `face` in the reader's language with the terms and the cards its English explains. The mode's sentences are
 * in no language's card table, so only their English names them. What its state adds is in its own glossary.
 */
function explained(face: FaceModel, found: BgCardEntry, { locale, will }: Told): FaceModel {
  const card = CATALOG[found.entry.def];
  if (locale === "en" || face.vanilla || card === undefined) return face;
  const given = will === undefined ? undefined : bgEntry(will)?.entry;
  const def = defOf(found, card, "en", given === undefined ? [] : [`Death: Get a ${given.name}.`]);
  const { glossary, mentions } = faceModel({ defId: def.id, def, radiant: face.radiant }, "en");
  const own = new Set(face.glossary.map(({ id }) => id));
  const read = glossary.filter(({ id }) => !own.has(id)).map((entry) => ({ ...entry, label: termWord(entry.id) }));
  return { ...face, mentions, glossary: [...face.glossary, ...read] };
}

/**
 * `face` with the mode's tier, terms and tribes. The entry's id kept the card's own words out; from here the card is its
 * catalog card, for its art. R9964001: its flavor and its set, which do not help play this mode, stay out.
 */
function inMode(drawn: FaceModel, found: BgCardEntry, defId: string, told: Told): FaceModel {
  const face = explained(drawn, found, told);
  const tribes = found.kind === "unit" ? (told.tribes ?? found.entry.tribes ?? []) : [];
  // R9946000: an All Unit covers all five tribes and shows one All chip in place of five.
  const chips: readonly BgTribe[] = FIVE_TRIBES.every((tribe) => tribes.includes(tribe)) ? ["All"] : tribes;
  const shown: FaceModel = {
    ...face,
    defId,
    known: false,
    set: null,
    tier: found.entry.tier,
    // A Unit's portrait prints its cost alone.
    cost: { value: String(found.entry.tier), text: formatNumber(found.entry.tier), tone: "base", alt: null },
    tagChips: chips.map((tribe) => ({ tag: tribe, text: tribeWord(tribe), full: tribeWord(tribe) })),
  };
  return withModeTerms(shown, found, named(face, face.vanilla ? "" : textOf(found, face.radiant)));
}

/** R9952002: the cards of a fight's board, which go by their catalog card's ids, as the mode has them. */
export function bgLookup(locale: Locale): CardLookup {
  const today = currentCatalogLookup();
  const known = new Map<string, CardInfo | undefined>();
  const read = (defId: string, radiant: boolean): CardInfo | undefined => {
    const found = entryOfDef(defId);
    const drawn = CATALOG[defId];
    if (found === null || drawn === undefined) return today(defId, radiant);
    // With no rarity: a Unit that comes to a fight is not a Legendary's entrance.
    const { rarity: _rarity, ...info } = infoOfDef(defId, defOf(found, drawn, locale, []), radiant);
    return { ...info, finish: (face) => inMode(face, found, defId, { locale }) };
  };
  return (defId, radiant) => {
    const key = `${defId} ${String(radiant)}`;
    if (!known.has(key)) known.set(key, read(defId, radiant));
    return known.get(key);
  };
}
