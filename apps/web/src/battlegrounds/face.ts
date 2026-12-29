// A Battlegrounds card's face (R9260002): its catalog card's art and frame, with its entry's tier, stats, words and
// tribes. The face model is given a definition made from the entry, so everything it works out (the glossary, what a
// Radiant face changes, the keywords gained) is worked out from the words the face prints.

import { CATALOG } from "@jackioh/cards";
import type { BgCardView, BgTribe } from "@jackioh/run";
import type { CardDef } from "@jackioh/shared";

import { readerComma, readerName, readerTerms } from "../cards/chinese.ts";
import { faceModel, type FaceModel } from "../cards/model.ts";
import { formatNumber, getLocale, t, type Locale } from "../i18n/i18n.ts";
import { bgConstants, bgEntry, type BgCardEntry } from "./content.ts";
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

/** An entry's words: those of its card's face that has the same, in whatever language the reader has them, or its own. */
function entryText(def: CardDef, text: string, locale: Locale): string {
  const own = (radiant: boolean, language: Locale): string => faceModel({ defId: def.id, def, radiant }, language).text.full;
  const face = text === "" ? undefined : [false, true].find((radiant) => own(radiant, "en") === text);
  return face === undefined ? t(text) : own(face, locale);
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

/** R9252000, R9252001, R9254006: what the shop made of a Unit that its stats and keywords do not show, as lines under its words. */
function shopLines(card: BgFaceCard, def: CardDef): string[] {
  const damage = def.params?.find((param) => param.key === "damage");
  const grown = card.grown?.["damage"];
  const multiplier = def.params?.find((param) => param.key === "multiplier");
  const tier = card.grown?.["tavernTier"];
  const will = card.will === undefined ? undefined : bgEntry(card.will)?.entry;
  const names = (card.worn ?? []).map((id) => bgEntry(id)?.entry).filter((entry) => entry !== undefined).map(entryName);
  return [
    ...(damage === undefined || grown === undefined
      ? []
      : [t("Its damage is now {amount}.", { amount: formatNumber((card.radiant ? damage.radiant : damage.base) + grown) })]),
    // R9947000: a Field Trap's X, a multiple of its player's tavern tier.
    ...(multiplier === undefined || tier === undefined
      ? []
      : [t("X is now {amount}.", { amount: formatNumber((card.radiant ? multiplier.radiant : multiplier.base) * tier) })]),
    ...(will === undefined ? [] : [t("Death: Add a {name} to your hand.", { name: entryName(will) })]),
    ...(names.length === 0 ? [] : [t("Equipped with {names}.", { names: names.join(readerComma()) })]),
  ];
}

/** The entry as a definition of the card game's shape, both of its faces, `more` under the words of each. */
function defOf({ kind, entry }: BgCardEntry, card: CardDef, locale: Locale, more: readonly string[]): CardDef {
  const { loc: _loc, params: _params, flavor: _flavor, ...rest } = card;
  const wordsOf = (text: string): string => [entryText(card, text, locale), ...more].filter((line) => line !== "").join("\n");
  const words = { base: wordsOf(entry.text), radiant: wordsOf(kind === "spell" ? entry.text : entry.radiantText) };
  if (kind !== "unit") {
    return {
      ...rest,
      id: entry.id,
      name: entryName(entry),
      tags: [],
      base: { ...card.base, text: words.base },
      radiant: { ...card.radiant, text: words.radiant },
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

/** The one whose rule in this mode is its own (R9944001). */
const CHARGE = "Charge";

/** Whether a Unit of the board is one. */
export function isStarshipPiece(card: BgCardView): boolean {
  return bgFace(card)?.keywords.some(({ kind }) => kind === PIECE) === true;
}

/** R9264002, R9944001: what a term means in this mode, where a Starship waits off the board and nobody Activates it, and any Unit may attack on arrival. */
function modeRule(entry: FaceModel["glossary"][number]): FaceModel["glossary"][number] {
  if (entry.id === CHARGE) return { ...entry, rule: t("Attacks at the start of combat") };
  if (entry.id !== PIECE) return entry;
  const pieces = formatNumber(bgConstants().starshipPieces);
  return {
    ...entry,
    rule: t("When it dies in a fight, it waits with your other Starship Pieces. Once your last Unit is gone, {pieces} or more of them launch as your Starship, with half of each one's Attack and Health", { pieces }),
  };
}

/** R9947000: how long a Trap or a Field Trap lasts, which the card game's glossary has no term for. */
function trapRules({ kind, entry }: BgCardEntry): FaceModel["glossary"] {
  if (kind !== "backrow" || entry.kind === "fieldSpell") return [];
  const stays = entry.kind === "fieldTrap";
  return [
    {
      id: stays ? "Field Trap" : "Trap",
      label: stays ? t("Field Trap") : t("Trap"),
      rule: stays
        ? t("Stays until you replace it. It springs once in a fight, when its moment comes, and is set again for your next fight")
        : t("Lasts for one fight, even if nothing sets it off"),
      section: "§5.1",
      tip: true,
    },
  ];
}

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
  const tribes = found.kind === "unit" ? (card.tribes ?? found.entry.tribes ?? []) : [];
  // The entry's id kept the card's own words out; from here the card is its catalog card, for its art and flavor.
  return {
    ...face,
    defId: drawn.id,
    tier: found.entry.tier,
    // A Unit's portrait prints its cost alone.
    cost: { value: String(found.entry.tier), text: formatNumber(found.entry.tier), tone: "base", alt: null },
    // R9255002: the card game's Vanilla also takes a Unit's gains, which this one keeps.
    glossary: [...trapRules(found), ...face.glossary.filter(({ id }) => !vanilla || id !== "Vanilla").map(modeRule)],
    tagChips: tribes.map((tribe) => ({ tag: tribe, text: tribeWord(tribe), full: tribeWord(tribe) })),
  };
}
