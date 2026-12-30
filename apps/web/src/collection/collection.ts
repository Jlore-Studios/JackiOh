// The collection screen's model (#1307, SPEC §14): its test ids and the pure helpers behind its
// panels, a card's strip (R1655000) and the account's tiles. EVERY NUMBER SHOWN COMES FROM A RESPONSE,
// `serverConfig.ts` OR THE SHIPPED CATALOG (CLAUDE.md rule 7): a set's total counts its collectible
// cards (§14: the non-token cards of a set that ships), and ownership is the server's row.

import { CATALOG } from "@jackioh/cards";
import type { CatalogSnapshot, Collection } from "@jackioh/validator";
import { SET_TRACK_UNLOCK_LEVEL } from "@jackioh/server-config";
import { SHIPPED_SETS, newestShippedSet, setShips, type CardDef, type SetName } from "@jackioh/shared";

import { readerName } from "../cards/chinese.ts";
import {
  CARD_SLOT_KINDS,
  DECK_SLOT_KINDS,
  STARSHIP_SLOT_KINDS,
  cosmeticsOf,
  type CardPicks,
  type Cosmetic,
  type CosmeticId,
  type DeckSlotKind,
  type StarshipSlotKind,
} from "../cards/cosmetics.ts";
import { FACE_SLOT_KINDS } from "../profile/face.ts";
import {
  DEFAULT_VARIANT,
  FIRST_RANK,
  defaultLookOf,
  isNextLevel,
  ladderOf,
  levelOf,
  levelOfPick,
  levelsBelow,
  levelsOn,
  variantsOn,
  wornLevel,
} from "../cards/versions.ts";
import { DEFAULT_FILTER, DEFAULT_SORT, type Ownership, type PoolFilter, type PoolSort, type SortKey } from "../game/deckbuilder/filters.ts";
import { deckVerdict, trioVerdict, triosHolding } from "../game/deckbuilder/workshop.ts";
import type { DeckItem, TrioItem } from "../game/deckbuilder/sync.ts";
import { formatNumber, joined, t } from "../i18n/i18n.ts";
import type { CollectionResponse, TrackRewards } from "../net/api.ts";
import { packName } from "../packs/packs.ts";
import { quantitiesOf } from "../shop/shop.ts";
import { COSMETICS, type CosmeticRarity } from "../wire/generated/cosmetics.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";

/** The panels that read for themselves; the quests panel owns its own read. R3335001: the Fleet track's is the tracks' read. */
export type CollectionPart = "cards" | "wallet" | "tracks" | "fleet" | "decks";

/** R3734000: the Collection's tabs, by `?section=`; Cards when it names none or an unknown one. */
export const COLLECTION_SECTIONS = ["cards", "decks", "cosmetics", "progress"] as const;
export type CollectionSection = (typeof COLLECTION_SECTIONS)[number];

/** The tab `?section=` names; an unknown name, or none, opens Cards. */
export function collectionSectionOf(search: string): CollectionSection {
  const named = new URLSearchParams(search).get("section");
  return COLLECTION_SECTIONS.find((section) => section === named) ?? "cards";
}

/** R3734000: the Cards tab's browse state: the deck builder's shared filter and sort (`filters.ts`) plus the ownership view; the route holds it, so it survives a tab switch. */
export type CardsBrowse = { filter: PoolFilter; sort: PoolSort; ownership: Ownership };

/** R3734000: the sorts the Cards tab offers: the issue's five; attack, health and type are the deck builder's, and win rate needs the statistics it reads. */
export const CARDS_SORTS: readonly SortKey[] = ["cost", "name", "rarity", "set", "newest"];

export const DEFAULT_CARDS_BROWSE: CardsBrowse = { filter: DEFAULT_FILTER, sort: DEFAULT_SORT, ownership: "all" };

export const collectionTestid = {
  screen: "collection-screen",
  jlore: "collection-jlore",
  cosmeticPacks: "collection-cosmetic-packs",
  noPacks: "collection-no-packs",
  loading: (part: CollectionPart) => `collection-loading-${part}`,
  error: (part: CollectionPart) => `collection-error-${part}`,
  /** R3349000: a card's "new" mark for a newly earned level. */
  newMark: (id: string) => `collection-new-${id}`,
  retry: (part: CollectionPart) => `collection-retry-${part}`,
  set: (set: string) => `collection-set-${set}`,
  completion: (set: string) => `collection-completion-${set}`,
  setProgress: (set: string) => `collection-set-progress-${set}`,
  card: (id: string) => `collection-card-${id}`,
  packs: (pack: string) => `collection-packs-${pack}`,
  track: (set: string) => `collection-track-${set}`,
  trackLevel: (set: string) => `collection-track-level-${set}`,
  trackXp: (set: string) => `collection-track-xp-${set}`,
  trackRewards: (set: string) => `collection-track-rewards-${set}`,
  trackLock: (set: string) => `collection-track-lock-${set}`,
  // R3335001: the Fleet track.
  fleet: "collection-fleet",
  fleetLevel: "collection-fleet-level",
  fleetXp: "collection-fleet-xp",
  fleetToday: "collection-fleet-today",
  fleetRewards: "collection-fleet-rewards",
  fleetReward: (id: string) => `collection-fleet-reward-${id}`,
  // R3335000: the Starship looks.
  starshipLooks: "collection-starship-looks",
  starshipEquipped: "collection-starship-equipped",
  cosmeticsTab: (tab: string) => `collection-cosmetics-tab-${tab}`,
  // R10041001: the picked hand of emotes (EmoteHandPicker).
  emoteHand: "collection-emote-hand",
  emoteLoading: "collection-emote-loading",
  emoteFailed: "collection-emote-failed",
  emoteRetry: "collection-emote-retry",
  emoteSlot: (slot: string) => `collection-emote-slot-${slot}`,
  emoteOption: (emote: string) => `collection-emote-option-${emote}`,
  emoteClear: "collection-emote-clear",
  emotePlay: "collection-emote-play",
  emoteEarn: "collection-emote-earn",
  tileEarn: (id: string) => `collection-tile-earn-${id}`,
  // R10043002: the wardrobe: a tile's star, how a locked one is got, the hero worn alone, the decks that override a kind, the
  // refused save, the counts and the preview of the player as an opponent sees them.
  tileStar: (id: string) => `collection-tile-star-${id}`,
  howToGet: "collection-how-to-get",
  shopLink: "collection-shop-link",
  heroOnly: "collection-hero-only",
  wardrobeLoading: "collection-wardrobe-loading",
  wardrobeFailed: "collection-wardrobe-failed",
  wardrobeRetry: "collection-wardrobe-retry",
  wardrobeError: "collection-wardrobe-error",
  wardrobeCount: (kind: string) => `collection-wardrobe-count-${kind}`,
  wardrobeNew: (kind: string) => `collection-wardrobe-new-${kind}`,
  wardrobeDecks: "collection-wardrobe-decks",
  wardrobePreview: "collection-wardrobe-preview",
  previewHero: "collection-wardrobe-preview-hero",
  previewBoard: "collection-wardrobe-preview-board",
  previewBack: "collection-wardrobe-preview-back",
  previewName: "collection-wardrobe-preview-name",
  previewRandom: "collection-wardrobe-preview-random",
  previewNext: "collection-wardrobe-preview-next",
  previewEmote: (emote: string) => `collection-wardrobe-preview-emote-${emote}`,
  body: "collection-body",
  // R3734000: the tabs, the Cards tab's grid, its owned count, its filters (a sidebar, or the button that opens the sheet),
  // and the Decks tab's tiles.
  tab: (section: CollectionSection) => `collection-tab-${section}`,
  grid: "collection-grid",
  count: "collection-count",
  filters: "collection-filters",
  filtersOpen: "collection-filters-open",
  filtersSheet: "collection-filters-sheet",
  cosmeticsSearch: "collection-cosmetics-search",
  cosmeticsSort: "collection-cosmetics-sort",
  decks: "collection-decks",
  deckTile: (id: string) => `collection-deck-${id}`,
  deckNew: "collection-deck-new",
  // R1655000: a card in context (CardCosmeticsView) and the account's tiles (AccountCosmeticTiles).
  cardView: "collection-card-view",
  cardViewFace: "collection-card-view-face",
  cardViewPreview: "collection-card-view-preview",
  cardViewText: "collection-card-view-text",
  cardViewClose: "collection-card-view-close",
  strip: (kind: string) => `collection-strip-${kind}`,
  stripItem: (id: string) => `collection-strip-item-${id}`,
  stripDefault: (kind: string) => `collection-strip-default-${kind}`,
  // R3015007: each variant's ladder (VariantLadders) and its levels' rungs.
  ladder: (variant: string) => `collection-ladder-${variant}`,
  rung: (id: string) => `collection-rung-${id}`,
  tiles: (kind: string) => `collection-tiles-${kind}`,
  tile: (id: string) => `collection-tile-${id}`,
  // R10040000, R10040002: a hero's preview: its favorite toggle, its entrance and its five lines.
  heroFavorite: "collection-hero-favorite",
  heroEntrance: "collection-hero-entrance",
  heroLine: (emote: string) => `collection-hero-line-${emote}`,
  // R1953001: a held cosmetic token offered on a locked cosmetic (TokenOffer), and its refusal.
  tokenOffer: (id: string) => `collection-token-offer-${id}`,
  tokenOfferError: (id: string) => `collection-token-offer-error-${id}`,
  // R2480000: the question the offer asks before it spends, and its two answers.
  tokenOfferDialog: (id: string) => `collection-token-offer-dialog-${id}`,
  tokenOfferConfirm: (id: string) => `collection-token-offer-confirm-${id}`,
  tokenOfferCancel: (id: string) => `collection-token-offer-cancel-${id}`,
  // R2730000: the fullscreen preview a held or inspected item opens, the only place a token is spent.
  preview: "collection-preview",
  previewScrim: "collection-preview-scrim",
  previewClose: "collection-preview-close",
  previewStatus: "collection-preview-status",
  // R5736000: what opens that preview from a Mythic's or full-art card's touch-hold detail and hover panel.
  previewOpen: "collection-preview-open",
  // R3016000: a card's look as the card, in hand and on the board, its Radiant toggle and hover panel.
  look: "collection-look",
  lookView: (view: string) => `collection-look-${view}`,
  lookRadiant: "collection-look-radiant",
  lookHover: "collection-look-hover",
  // R3016001: the equip and buy screen (LooksScreen), its opener, its rungs' actions and its payment question.
  looksOpen: "collection-looks-open",
  looks: "collection-looks",
  looksClose: "collection-looks-close",
  looksRung: (id: string) => `collection-looks-rung-${id}`,
  looksEquip: (id: string) => `collection-looks-equip-${id}`,
  looksBuy: (id: string) => `collection-looks-buy-${id}`,
  looksMissing: (id: string) => `collection-looks-missing-${id}`,
  /** R5857000: a next level's Try again. */
  looksRetry: (id: string) => `collection-looks-retry-${id}`,
  looksNeeds: (id: string) => `collection-looks-needs-${id}`,
  looksError: (id: string) => `collection-looks-error-${id}`,
  looksDialog: (id: string) => `collection-looks-dialog-${id}`,
  looksPay: (id: string, way: string) => `collection-looks-pay-${id}-${way}`,
  looksConfirm: (id: string) => `collection-looks-confirm-${id}`,
  looksCancel: (id: string) => `collection-looks-cancel-${id}`,
  // R3013001: a card's proficiency in its card view (ProficiencyPanel), its level, its plays and its stamps.
  proficiency: "collection-proficiency",
  proficiencyLevel: "collection-proficiency-level",
  proficiencyPlays: "collection-proficiency-plays",
  stamp: (level: number) => `collection-stamp-${String(level)}`,
  stampNone: "collection-stamp-none",
} as const;

export const COLLECTED_DEFS: readonly CardDef[] = Object.values(CATALOG).filter((def) => !def.token && setShips(def.set));

export type SetCompletion = {
  set: SetName;
  owned: number;
  total: number;
  cards: { def: CardDef; owned: boolean }[];
};

export function setCompletions(collection: CollectionResponse, defs: readonly CardDef[] = COLLECTED_DEFS): SetCompletion[] {
  const quantities = quantitiesOf(collection);
  return SHIPPED_SETS.map((set) => {
    const cards = defs
      .filter((def) => def.set === set && !def.token)
      .map((def) => ({ def, owned: (quantities.get(def.id) ?? 0) > 0 }));
    return { set, owned: cards.filter((card) => card.owned).length, total: cards.length, cards };
  });
}

/** What a level pays, the parts above 0 in a player's words. */
export function rewardWords(rewards: TrackRewards, setId: SetName): string {
  const parts: string[] = [];
  if (rewards.jlore > 0) parts.push(t("{jlore} Jlore", { jlore: formatNumber(rewards.jlore) }));
  if (rewards.setPacks > 0) {
    parts.push(t("{count} × {pack}", { count: formatNumber(rewards.setPacks), pack: packName(setId) }));
  }
  if (rewards.cardTokens > 0) parts.push(t("{count} × card token", { count: formatNumber(rewards.cardTokens) }));
  return joined(parts, t(", "));
}

/** How a locked track unlocks (R1302003): the newest set's track reaching its unlock level, then one older set a game. */
export function lockWords(): string {
  return t(
    "Locked: unlocks once the {newest} track reaches level {level}. Older sets then unlock one per game, the most recent first.",
    { newest: t(newestShippedSet()), level: formatNumber(SET_TRACK_UNLOCK_LEVEL) },
  );
}

/** R711000: a catalog card's name as the reader reads it (`readerName`), else its id. */
export function cardNameOf(cardId: string): string {
  const def = CATALOG[cardId];
  return def === undefined ? cardId : readerName(def);
}

export function cosmeticKindWords(kind: Cosmetic["kind"]): string {
  switch (kind) {
    case "foil":
      return t("Foil");
    case "finish":
      return t("Finish");
    case "border":
      return t("Border");
    case "table":
      return t("Playmat");
    case "field":
      return t("Backdrop");
    case "cardBack":
      return t("Card back");
    case "fullArt":
      return t("Full art");
    case "portrait":
      return t("Portrait");
    case "emote":
      return t("Emote");
    case "version":
      return t("Version");
    case "augment":
      return t("Augments");
    case "starshipHull":
      return t("Hull design");
    case "starshipLivery":
      return t("Livery");
    case "starshipTrail":
      return t("Engine trail");
    case "starshipPieceSkin":
      return t("Piece skin");
    case "profilePicture":
      return t("Profile picture");
    case "profileFrame":
      return t("Picture frame");
  }
}

/** R1655000: the kinds a card's strip offers, in the registry's order. R3015007: its versions are its ladders (`cardLadders`). */
export const STRIP_KINDS = CARD_SLOT_KINDS;
export type StripKind = (typeof STRIP_KINDS)[number];

/** R1655000, R2725000: the normal face, the Default variant's first level (R3015000) and a pick of its own, which no registry entry names. */
export const NO_FULL_ART_ID = "no-full-art";

export type StripItem = {
  kind: StripKind;
  id: string;
  name: string;
  rarity: CosmeticRarity;
  owned: boolean;
};

export type StripGroup = { kind: StripKind; items: StripItem[] };

/** R1655000: what a card may wear of its foils, finishes and borders, default first. R3015007: its versions are its ladders (`cardLadders`). */
export function cardStrip(defId: string, canEquip: (defId: string, cosmeticId: CosmeticId) => boolean): StripGroup[] {
  return CARD_SLOT_KINDS.map((kind) => ({
    kind,
    items: cosmeticsOf(kind).map((cosmetic) => ({
      kind,
      id: cosmetic.id,
      name: cosmeticName(cosmetic.id),
      rarity: cosmetic.rarity,
      owned: canEquip(defId, cosmetic.id),
    })),
  }));
}

/** R3015007: one level of a card's variant, as its ladder shows it. */
export type Rung = {
  id: string;
  rank: number;
  name: string;
  rarity: CosmeticRarity;
  owned: boolean;
  /** Not owned, and every level below it is: the one rung a token is offered on (R3015004). */
  next: boolean;
  needs: string | null;
};

export type Ladder = { variant: string; name: string; rungs: Rung[] };

function levelName(id: string): string {
  if (id === NO_FULL_ART_ID) return t("Normal");
  return cosmeticName(id);
}

/** R3015007: a card's variants as ladders, the Default first (its first level the normal face, always owned), then each variant offered (R3015000); a rung is owned as `canEquip` says, the next one marked (R3015004), a locked one naming what it needs. R3343002: the Default's first rung is named by the card's default look (R3343001, a Mythic's "Full art"), and a variant whose first level that look is, offered nowhere there, is listed from the level above it, owned by everyone (R3343000), so its first offered rung is next with nothing owned. */
export function cardLadders(defId: string, canEquip: (defId: string, cosmeticId: string) => boolean): Ladder[] {
  const shown = defaultLookOf(defId);
  const owns = (card: string, id: string): boolean => id === NO_FULL_ART_ID || id === shown || canEquip(card, id);
  return variantsOn(defId).map((variant) => {
    const levels = levelsOn(defId, variant);
    const rungs: Rung[] = levels.map((id) => {
      const entry = COSMETICS.find((cosmetic) => cosmetic.id === id);
      const owned = owns(defId, id);
      const next = !owned && isNextLevel(id, defId, owns);
      const missing = levelsBelow(id).filter((below) => !owns(defId, below));
      const needs = owned || next ? null : (missing.at(-1) ?? null);
      return {
        id,
        rank: levelOf(id)?.rank ?? FIRST_RANK,
        name: levelName(id),
        rarity: entry?.rarity ?? "Common",
        owned,
        next,
        needs: needs === null ? null : levelName(needs),
      };
    });
    if (variant !== DEFAULT_VARIANT) return { variant, name: levelName(ladderOf(variant)[0] ?? variant), rungs };
    const normal: Rung = { id: NO_FULL_ART_ID, rank: FIRST_RANK, name: levelName(shown ?? NO_FULL_ART_ID), rarity: "Common", owned: true, next: false, needs: null };
    return { variant, name: t("Default"), rungs: [normal, ...rungs] };
  });
}

/** R3015005, R3015007: the rung a card's pick wears: the level it names (an older shape mapped as the server maps it), else the highest below it that `owns` takes; the normal face if none, no rung with no pick (the Full-art cards setting decides). R3016001: the equip and buy screen marks the same one. */
export function equippedRung(defId: string, picks: CardPicks, owns: (defId: string, id: string) => boolean): string | null {
  if (picks.fullArt === undefined && picks.augments === undefined) return null;
  return wornLevel(levelOfPick(defId, picks.fullArt, picks.augments), (id) => owns(defId, id)) ?? NO_FULL_ART_ID;
}

export type AccountTile = { cosmetic: Cosmetic; owned: boolean };

/** R3335002: how an earned-only cosmetic is earned: the Fleet track level that pays it (R3335001), the Puzzle Hall of Fame puzzles solved (R8366003), or reaching Jlorious (R3335003); null for any other. */
export function earnWords(cosmetic: {
  readonly kind: string;
  readonly jlorious?: boolean | undefined;
  readonly track?: string | null | undefined;
  readonly trackLevel?: number | null | undefined;
}): string | null {
  if (cosmetic.jlorious === true) return t("Jlorious on the ladder");
  if (cosmetic.track === "fleet" && typeof cosmetic.trackLevel === "number") {
    return t("Fleet track level {level}", { level: formatNumber(cosmetic.trackLevel) });
  }
  if (cosmetic.track === "hallOfFame" && typeof cosmetic.trackLevel === "number") {
    return t("Solve {count} in the Puzzle hall of fame", { count: formatNumber(cosmetic.trackLevel) });
  }
  return null;
}

/** How a locked cosmetic is got, in a sentence (§14.2, §14.5): an earned-only one its own way; no token buys a Mythic (R2728000), and the Chase Shard a chase alone. Null for one every account has. */
export function howToGet(cosmetic: Cosmetic): string | null {
  if (cosmetic.default || cosmetic.starter) return null;
  const earned = earnWords(cosmetic);
  if (earned !== null) return t("How to get it: {way}.", { way: earned });
  if (!cosmetic.chase) return t("From cosmetic packs, duplicate cards, or an Epic or Legendary cosmetic token.");
  return cosmetic.rarity === "Mythic"
    ? t("From cosmetic packs, duplicate cards or a full Chase Shard bar. No token buys one.")
    : t("From cosmetic packs, duplicate cards, a Legendary cosmetic token or a full Chase Shard bar.");
}

/** R10043002: the wardrobe's tabs, each a registry kind and `?kind=`'s name for it; the four Starship kinds share one. */
export const WARDROBE_KINDS = [...FACE_SLOT_KINDS, "portrait", "emote", ...DECK_SLOT_KINDS, "starship"] as const;
export type WardrobeKind = (typeof WARDROBE_KINDS)[number];

/** The tab `?kind=` names, or null. */
export function wardrobeKindOf(search: string): WardrobeKind | null {
  const named = new URLSearchParams(search).get("kind");
  return WARDROBE_KINDS.find((kind) => kind === named) ?? null;
}

/** What `kind`'s tab lists, in the registry's order. A hero's portrait is a profile picture too (R10039001), and is counted with the heroes. */
export function wardrobeTiles(kind: WardrobeKind, owns: (id: string) => boolean): AccountTile[] {
  const kinds: readonly Cosmetic["kind"][] = kind === "starship" ? STARSHIP_SLOT_KINDS : [kind];
  return kinds.flatMap((one) => cosmeticsOf(one).map((cosmetic) => ({ cosmetic, owned: owns(cosmetic.id) })));
}

/** R1579000, R1655000: `kind`'s entries in the registry's order, owned as `owns` says (R1833000: a default and a starter are every account's, §14.2). R3335000: a Starship kind's too. */
export function accountTiles(kind: DeckSlotKind | StarshipSlotKind, owns: (id: string) => boolean): AccountTile[] {
  return cosmeticsOf(kind).map((cosmetic) => ({ cosmetic, owned: owns(cosmetic.id) }));
}

/** R3734000: the ids of the cards `collection` holds a copy of, which the Cards tab's owned and missing views read. */
export function ownedIds(collection: CollectionResponse): Set<string> {
  const owned = new Set<string>();
  for (const [id, quantity] of quantitiesOf(collection)) if (quantity > 0) owned.add(id);
  return owned;
}

export type DeckMode = "bo1" | "bo3";

/** R3734000: the modes a deck can play, from the validator's verdicts and no client rule (rule 7): Best of 1 when the deck's own verdict is ok, Conquest when some trio holding it is. */
export function deckModes(
  deck: DeckItem,
  decks: readonly DeckItem[],
  trios: readonly TrioItem[],
  catalog: CatalogSnapshot,
  collection: Collection | null,
  nameLength: number,
): DeckMode[] {
  const modes: DeckMode[] = [];
  if (deckVerdict(deck, catalog, collection, nameLength).ok) modes.push("bo1");
  if (triosHolding(deck.id, trios).some((trio) => trioVerdict(trio, decks, catalog, collection, nameLength).ok)) modes.push("bo3");
  return modes;
}
