// Patch card diffs (brief B4.2; R388) compare snapshots, unknown fields included so no change is lost.
// Text uses `fillParams` and R277 word diffs (R432; B2.7, B2.5, B3.4; R279; E36; R507). Public catalog
// data only (rule 7).

import { fillParams, keywordKey, type CardCost, type CardDef, type CardDefs, type CardFace, type Param } from "@jackioh/shared";

import { POWER_WORDS } from "../cards/faceData.ts";
import { wordDiff } from "../cards/model.ts";
import type { Utf16Range as TextRange } from "../wire/generated/Utf16Range.ts";

export type FaceKey = "base" | "radiant";

/** A card a value names: its id, and its definition where the snapshot (`DiffNames`) has it. */
export type NamedCard = { readonly id: string; readonly def?: CardDef };

export type ValueChange = {
  readonly kind: "value";
  readonly field: string;
  readonly label: string;
  readonly before: string;
  readonly after: string;
  /** On `refs` and `snapshotOf`: the cards each side's English names, so a reader's language can name them (R711000). */
  readonly cards?: { readonly before: readonly NamedCard[]; readonly after: readonly NamedCard[] };
};

export type TextChange = {
  readonly kind: "text";
  readonly field: "base.text" | "radiant.text";
  readonly label: string;
  readonly before: string;
  readonly after: string;
  readonly added: readonly TextRange[];
  readonly removed: readonly TextRange[];
};

export type FieldChange = ValueChange | TextChange;

export type CardDelta =
  | { readonly kind: "added"; readonly id: string; readonly def: CardDef }
  | { readonly kind: "removed"; readonly id: string; readonly def: CardDef }
  | {
      readonly kind: "changed";
      readonly id: string;
      readonly before: CardDef;
      readonly def: CardDef;
      readonly changes: readonly FieldChange[];
    };

export const NONE = "none";
export const NOT_RECORDED = "not recorded";

/** #2607: `printed` and `data` (R507: no face prints it) keys get a line under the name `patches ship`
 * records (`changed_fields`, R388); a `face` is diffed field by field; an `ignored` key is never a change. */
type KeyRole = "printed" | "data" | "face" | "ignored";

/** A key `CardDef` gains with no entry here, or an entry for a key it lost, fails the web's typecheck
 * (#2607). R507: fields without printed faces are listed by name. R1748001 and R1748002's flags are the
 * Buff's data, as is the Core card a Training Grounds copy named (v0.5.5 to v0.5.7; R2511001). A
 * Resource's face prints its Credits (R2521009). */
const CARD_KEYS = {
  // A delta's `id`, never one of its changes.
  id: "ignored",
  index: "printed",
  name: "printed",
  set: "printed",
  type: "printed",
  tags: "printed",
  rarity: "printed",
  printedRarity: "printed",
  // R1437000: display only and in no snapshot, so a change to it alone is no card change.
  flavor: "ignored",
  token: "printed",
  cost: "printed",
  refs: "data",
  params: "data",
  dealsDamage: "data",
  usesPlague: "data",
  // R8393001: which numbers a Spell in hand shows raised by Spell Damage.
  spellDamage: "data",
  resource: "printed",
  loc: "data",
  radiantFallback: "printed",
  // A Fuse's and a crafter's (R179, R882), on a transient definition no snapshot holds.
  ingredients: "data",
  craft: "data",
  snapshotOf: "data",
  // R9249053: display only, on a set that no patch lists.
  lookOf: "ignored",
  base: "face",
  radiant: "face",
} as const satisfies Record<keyof CardDef, KeyRole>;

type CardKey = keyof typeof CARD_KEYS;
type LabeledKey = { [K in CardKey]: (typeof CARD_KEYS)[K] extends "printed" | "data" ? K : never }[CardKey];
type FaceField = `${FaceKey}.${"type" | "stats" | "keywords" | "text" | "grants"}`;

export const FIELD_LABEL = {
  name: "Name",
  cost: "Cost",
  type: "Type",
  "base.type": "Base type",
  "radiant.type": "Radiant type",
  rarity: "Rarity",
  printedRarity: "Printed rarity",
  tags: "Tags",
  "base.stats": "Stats",
  "radiant.stats": "Radiant stats",
  "base.keywords": "Keywords",
  "radiant.keywords": "Radiant keywords",
  "base.text": "Text",
  "radiant.text": "Radiant text",
  "base.grants": "Granted ability",
  "radiant.grants": "Radiant granted ability",
  params: "Tunable numbers",
  refs: "Cards it names",
  loc: "Lines of code",
  index: "Number",
  set: "Set",
  token: "Token",
  radiantFallback: "Radiant form",
  dealsDamage: "Deals damage",
  usesPlague: "Uses its Plague Counters",
  spellDamage: "Numbers Spell Damage raises",
  snapshotOf: "Copy of",
  resource: "Resource prices",
  ingredients: "Ingredients",
  craft: "Recipe",
} as const satisfies Record<LabeledKey | FaceField, string>;

const DATA_ONLY_FIELDS: ReadonlySet<string> = new Set(Object.entries(CARD_KEYS).flatMap(([key, role]) => (role === "data" ? [key] : [])));

const KNOWN_KEYS: ReadonlySet<string> = new Set(Object.keys(CARD_KEYS));

/** R432's words, an embiggen card's included (R1175000), its Embiggened version by its premium (R5109001). */
export function costText(cost: CardCost): string {
  if (typeof cost === "number") return `(${String(cost)}) Cost`;
  if (cost === "X") return "(X) Cost";
  return `(${String(cost.base)}) Cost, Embiggened (+${String(cost.embiggen - cost.base)})`;
}

/** R10343009: a printed stat with its multiple of X, "2+3X", or "3X" with nothing printed. */
function withX(printed: number, multiple: number): string {
  const x = multiple === 1 ? "X" : `${String(multiple)}X`;
  return printed === 0 ? x : `${String(printed)}+${x}`;
}

export function statsText(face: CardFace): string {
  const { attack = 0, health = 0, xStats } = face;
  if (xStats !== undefined) return `[${withX(attack, xStats.attack)}/${withX(health, xStats.health)}]`;
  if (face.attack === undefined && face.health === undefined) return "";
  return `${String(attack)}/${String(health)}`;
}

function listText(items: readonly string[]): string {
  return items.length === 0 ? NONE : items.join(", ");
}

/** R1748000, R2261001: the mark a catalog shipped before issue #3888 carries, which R3888001's `read` replaced. */
type LegacyParam = Param & { cry?: true | "base" | "radiant" };

/** R3888001 */
const READ_WORDS: Record<NonNullable<Param["read"]>, string> = {
  cry: "read only by its Cry",
  combo: "read only by its Combo",
  castOnDraw: "read only as it is cast on draw",
  awaken: "read only as it awakens",
  evolve: "read only as it evolves",
  handOrDeck: "read only in a hand or a deck",
  graveyard: "read only in a graveyard",
};

function paramText(param: LegacyParam): string {
  const parts = [`${param.key} ${String(param.base)}`];
  if (param.radiant !== param.base) parts.push(`Radiant ${String(param.radiant)}`);
  if (param.step !== undefined) parts.push(`step ${String(param.step)}`);
  if (param.min !== undefined) parts.push(`at least ${String(param.min)}`);
  if (param.max !== undefined) parts.push(`at most ${String(param.max)}`);
  if (param.tunedOn === "radiant") parts.push("tuned on the Radiant face only");
  if (param.tunedOn === "base") parts.push("tuned on the base face only");
  if (param.power !== undefined) parts.push(`tuned only while the card has ${POWER_WORDS[param.power]?.title ?? param.power}`);
  // R3888001: a Buff or a Nerf reaches it only where R3888000's table calls that live.
  if (param.read !== undefined) {
    const face = param.readOn === "base" ? " on the base face" : param.readOn === "radiant" ? " on the Radiant face" : "";
    parts.push(`${READ_WORDS[param.read]}${face}`);
  }
  // R1748000: only the card's Cry reads it, out of a Nerf's and a Buff's reach on the field, on the one
  // face it names (R2261001).
  if (param.cry === true) parts.push("tuned only off the field");
  if (param.cry === "base") parts.push("tuned only off the field on the base face");
  if (param.cry === "radiant") parts.push("tuned only off the field on the Radiant face");
  parts.push(param.better === "up" ? "more is better" : "less is better");
  return parts.join(", ");
}

/** ME-GRANT: numbers filled in as its text's are. */
function grantsText(def: CardDef, face: FaceKey): string {
  const grants = Object.values(def[face].grants ?? {});
  if (grants.length === 0) return NONE;
  return grants.map((text) => fillParams({ ...def, base: { ...def.base, text }, radiant: { ...def.radiant, text } }, face)).join(" ");
}

function paramsText(params: readonly Param[] | undefined): string {
  return params === undefined || params.length === 0 ? NONE : params.map(paramText).join("; ");
}

function namedCards(ids: readonly string[] | undefined, defs: CardDefs | undefined): NamedCard[] {
  return (ids ?? []).map((id) => {
    const def = defs?.[id];
    return def === undefined ? { id } : { id, def };
  });
}

/** By each card's name in the snapshot, in English: the reader's language is read where the line is drawn. */
function cardsText(cards: readonly NamedCard[]): string {
  return listText(cards.map((card) => card.def?.name ?? card.id));
}

function copiedCards(def: CardDef, defs: CardDefs | undefined): NamedCard[] {
  return namedCards(def.snapshotOf === undefined ? [] : [def.snapshotOf], defs);
}

/** R1840000, R1840001: what a sale fetches, the Credits its face prints (R2521009), and the Marketplace's ask. */
function resourceText(resource: CardDef["resource"]): string {
  if (resource === undefined) return NONE;
  const prices = (price: typeof resource.base): string =>
    `sells for ${String(price.sellMin)}–${String(price.sellMax)} Credits, bought for ${String(price.buy)} Credits`;
  return `${resource.rarity}, ${prices(resource.base)}; Radiant ${prices(resource.radiant)}`;
}

function dataText(value: unknown): string {
  if (value === undefined) return NONE;
  return typeof value === "string" ? value : JSON.stringify(value);
}

export type DiffNames = { readonly before?: CardDefs; readonly after?: CardDefs };

export function diffCard(before: CardDef | undefined, after: CardDef | undefined, names: DiffNames = {}): CardDelta | null {
  if (before === undefined && after === undefined) return null;
  if (before === undefined) return after === undefined ? null : { kind: "added", id: after.id, def: after };
  if (after === undefined) return { kind: "removed", id: before.id, def: before };
  const changes = fieldChanges(before, after, names);
  return changes.length === 0 ? null : { kind: "changed", id: after.id, before, def: after, changes };
}

function fieldChanges(before: CardDef, after: CardDef, names: DiffNames): FieldChange[] {
  const out: FieldChange[] = [];
  const value = (field: keyof typeof FIELD_LABEL, was: string, now: string): void => {
    if (was !== now) out.push({ kind: "value", field, label: FIELD_LABEL[field], before: was, after: now });
  };
  const cardsValue = (field: "refs" | "snapshotOf", was: readonly NamedCard[], now: readonly NamedCard[]): void => {
    const wasText = cardsText(was);
    const nowText = cardsText(now);
    if (wasText !== nowText) {
      out.push({ kind: "value", field, label: FIELD_LABEL[field], before: wasText, after: nowText, cards: { before: was, after: now } });
    }
  };

  value("name", before.name, after.name);
  value("cost", costText(before.cost), costText(after.cost));
  value("type", before.type, after.type);
  for (const face of ["base", "radiant"] as const) {
    // B2.7: report a card's new type only once.
    const was = before[face].type;
    const now = after[face].type;
    if (was !== now) value(`${face}.type`, was ?? before.type, now ?? after.type);
  }
  value("rarity", before.rarity, after.rarity);
  value("printedRarity", before.printedRarity ?? NONE, after.printedRarity ?? NONE);
  value("tags", listText(before.tags), listText(after.tags));
  for (const face of ["base", "radiant"] as const) {
    value(`${face}.stats`, statsText(before[face]) || NONE, statsText(after[face]) || NONE);
  }
  for (const face of ["base", "radiant"] as const) {
    value(`${face}.keywords`, listText(before[face].keywords.map(keywordKey)), listText(after[face].keywords.map(keywordKey)));
  }
  for (const face of ["base", "radiant"] as const) {
    const was = fillParams(before, face);
    const now = fillParams(after, face);
    if (was !== now) {
      const diff = wordDiff(was, now);
      out.push({
        kind: "text",
        field: `${face}.text`,
        label: FIELD_LABEL[`${face}.text`],
        before: was,
        after: now,
        added: diff.added,
        removed: diff.removed,
      });
    }
  }
  for (const face of ["base", "radiant"] as const) {
    value(`${face}.grants`, grantsText(before, face), grantsText(after, face));
  }
  const paramsBefore = paramsText(before.params);
  const paramsAfter = paramsText(after.params);
  value("params", paramsBefore, paramsAfter);
  cardsValue("refs", namedCards(before.refs, names.before), namedCards(after.refs, names.after));
  value("loc", before.loc === undefined ? NOT_RECORDED : String(before.loc), after.loc === undefined ? NOT_RECORDED : String(after.loc));
  value("index", `#${before.index}`, `#${after.index}`);
  value("set", before.set, after.set);
  value("token", before.token ? "yes" : "no", after.token ? "yes" : "no");
  value(
    "radiantFallback",
    before.radiantFallback === true ? "the base face, doubled" : "printed",
    after.radiantFallback === true ? "the base face, doubled" : "printed",
  );
  value("dealsDamage", before.dealsDamage === true ? "yes" : "no", after.dealsDamage === true ? "yes" : "no");
  value("usesPlague", before.usesPlague === true ? "yes" : "no", after.usesPlague === true ? "yes" : "no");
  value("spellDamage", listText(before.spellDamage ?? []), listText(after.spellDamage ?? []));
  cardsValue("snapshotOf", copiedCards(before, names.before), copiedCards(after, names.after));
  value("resource", resourceText(before.resource), resourceText(after.resource));
  value("ingredients", dataText(before.ingredients), dataText(after.ingredients));
  value("craft", dataText(before.craft), dataText(after.craft));

  // Anything else the catalog grows: reported under its key rather than dropped.
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  const loose = (def: CardDef, key: string): unknown => (def as unknown as Record<string, unknown>)[key];
  for (const key of [...keys].filter((candidate) => !KNOWN_KEYS.has(candidate)).sort()) {
    const was = dataText(loose(before, key));
    const now = dataText(loose(after, key));
    if (was !== now) out.push({ kind: "value", field: `data:${key}`, label: key, before: was, after: now });
  }
  return out;
}

export function printsOnFace(change: FieldChange): boolean {
  return !DATA_ONLY_FIELDS.has(change.field) && !change.field.startsWith("data:");
}

export function dataOnly(delta: CardDelta): boolean {
  return delta.kind === "changed" && !delta.changes.some(printsOnFace);
}

/** R507: show Radiant only when every printed change is Radiant-specific. */
export function faceShown(delta: CardDelta): FaceKey {
  if (delta.kind !== "changed") return "base";
  const printed = delta.changes.filter(printsOnFace);
  return printed.length > 0 && printed.every((change) => change.field.startsWith("radiant.")) ? "radiant" : "base";
}

export function changedWords(change: TextChange): { added: string[]; removed: string[] } {
  return {
    added: change.added.map((range) => change.after.slice(range.start, range.end)),
    removed: change.removed.map((range) => change.before.slice(range.start, range.end)),
  };
}
