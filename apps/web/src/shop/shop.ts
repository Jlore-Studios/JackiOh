// The Jlore shop's model (#1309, §14.1, §14.5, §14.6): test ids and pure helpers for the shop, the token
// picker and the cosmetic packs. EVERY NUMBER SHOWN COMES FROM THE SERVER (rule 7): nothing here prices,
// counts or decides. The pickers' filters only mirror the server's `choice_of`, which re-refuses every
// redemption. Cosmetic rarity is its own scale (never a card's `PrintedRarity`, R1333000): a token buys at its
// tier or below on the COSMETIC's rarity, and none exceeds Legendary, so none reaches a Mythic (R1305003,
// R2728000).

import { CATALOG } from "@jackioh/cards";
import { MAX_COPIES } from "@jackioh/engine/config";
import { GLOBAL_PACK_NAME, PACKS_BUY_MAX } from "@jackioh/server-config";
import { SHIPPED_SETS } from "@jackioh/shared";

import { COSMETICS, type CosmeticRarity } from "../wire/generated/cosmetics.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { earnedOnly } from "../cards/cosmetics.ts";
import { impliedBy, isNextLevel, isOfferedId, offeredOn } from "../cards/versions.ts";
import type {
  BoughtPackResponse,
  CollectionResponse,
  CosmeticSlot,
  CosmeticTokenStep,
  OpeningBarsAnswer,
  OwnedCosmeticsResponse,
  PacksResponse,
  TokenBarsResponse,
} from "../net/api.ts";
import { cosmeticName } from "../cards/cosmeticNames.ts";
import { COSMETIC_NAMES } from "../wire/generated/cosmeticNames.ts";

export type RegistryCosmetic = {
  readonly id: string;
  readonly kind: string;
  readonly name: string;
  readonly rarity: CosmeticRarity;
  readonly default: boolean;
  readonly starter: boolean;
  readonly chase: boolean;
  /** R2755000: owned only by reaching Jlorious; written only where true. */
  readonly jlorious?: boolean | undefined;
  /** R3335002: the earned track that alone pays it (the Fleet track's, R3335001), and its level there. */
  readonly track?: string | undefined;
  readonly trackLevel?: number | undefined;
  readonly card?: string | undefined;
};

export const REGISTRY: readonly RegistryCosmetic[] = (COSMETICS as unknown as readonly Omit<RegistryCosmetic, "name">[]).map(
  (cosmetic) => ({ ...cosmetic, name: COSMETIC_NAMES[cosmetic.id] ?? cosmetic.id }),
);

/** Mirrors `CosmeticRarity::tier`. */
export const COSMETIC_TIER_ORDER: readonly CosmeticRarity[] = ["Common", "Rare", "Epic", "Legendary", "Mythic"];

export function cosmeticTier(rarity: CosmeticRarity): number {
  return COSMETIC_TIER_ORDER.indexOf(rarity);
}

/** `CosmeticKind::is_per_card` (R2725000: a version and an augment too); the rest sit on the account. */
const PER_CARD_KINDS: readonly string[] = ["foil", "finish", "border", "fullArt", "version", "augment"];

export function isPerCardKind(kind: string): boolean {
  return PER_CARD_KINDS.includes(kind);
}

export const shopTestid = {
  /** R1580000: the body scrolls, the page does not. */
  screen: "shop-screen",
  body: "shop-body",
  panel: "shop-panel",
  loading: "shop-loading",
  loadError: "shop-load-error",
  retry: "shop-retry",
  wallet: "shop-wallet",
  /** The grid of one tile per shipped pack kind (#5819). */
  grid: "shop-grid",
  /** One set family's row (R10187000), by its base set. */
  row: (set: string) => `shop-row-${set}`,
  tile: (pack: string) => `shop-tile-${pack}`,
  price: (pack: string) => `shop-price-${pack}`,
  /** A dialog on desktop, a sheet on a phone (#5819). */
  detail: "shop-detail",
  detailObject: "shop-detail-object",
  /** R10188000: the stage behind the detail's pack, and its fixed places, the front one being 0. */
  stage: "shop-stage",
  stageSlot: (index: number) => `shop-stage-slot-${String(index)}`,
  detailOdds: "shop-detail-odds",
  qty: "shop-qty",
  dec: "shop-qty-dec",
  inc: "shop-qty-inc",
  quick: (count: number) => `shop-quick-${String(count)}`,
  total: "shop-total",
  /** The question Buy asks before it spends (#5819, R2683000's pattern). */
  ask: "shop-ask",
  confirm: "shop-confirm",
  cancel: "shop-cancel",
  /** The bought state the answer leaves the detail in (#5819). */
  bought: "shop-bought",
  openNow: "shop-open-now",
  keepShopping: "shop-keep-shopping",
  detailError: "shop-detail-error",
  held: (pack: string) => `shop-held-${pack}`,
  buy: (pack: string) => `shop-buy-${pack}`,
  packObject: (pack: string) => `shop-pack-${pack}`,
  fly: (pack: string) => `shop-fly-${pack}`,
  shortfall: (pack: string) => `shop-shortfall-${pack}`,
  tokenPanel: "token-panel",
  tokenLoading: "token-loading",
  tokenLoadError: "token-load-error",
  tokenRetry: "token-retry",
  cardBar: "token-card-bar",
  cosmeticBar: "token-cosmetic-bar",
  nextStep: "token-next-step",
  heldCard: "token-held-card",
  heldRare: "token-held-rare",
  heldEpic: "token-held-epic",
  heldLegendary: "token-held-legendary",
  heldPack: "token-held-pack",
  cosmeticSpend: "token-cosmetic-spend",
  cardHint: "token-card-hint",
  packsPanel: "cosmetic-packs-panel",
  packsLoading: "cosmetic-packs-loading",
  packsLoadError: "cosmetic-packs-load-error",
  packsRetry: "cosmetic-packs-retry",
  packsError: "cosmetic-packs-error",
  unopened: "cosmetic-packs-unopened",
  // The panel draws no odds (R1665000 moved them to /purchases); the ids stay so the Shop route's
  // test can assert nothing wears them.
  odds: "cosmetic-packs-odds",
  flooredOdds: "cosmetic-packs-floored-odds",
  open: "cosmetic-packs-open",
  cosmeticPackObject: "cosmetic-packs-object",
  openingBars: "cosmetic-opening-bars",
  reveal: "cosmetic-reveal",
  equipLink: "cosmetic-packs-equip",
  slot: (index: number) => `cosmetic-slot-${String(index)}`,
  equip: (index: number) => `cosmetic-slot-${String(index)}-equip`,
  /** R3015003: an out-of-order pull granted the levels below too. */
  below: (index: number) => `cosmetic-slot-${String(index)}-below`,
  shardBar: "shard-bar",
  shardBurst: "shard-burst",
  shardReveal: "shard-reveal",
  shardChoice: "shard-choice",
  shardEmpty: "shard-empty",
  chasePick: (id: string) => `shard-pick-${id}`,
  chaseCards: (id: string) => `shard-cards-${id}`,
  chasePreview: (id: string) => `shard-preview-${id}`,
  // R10042001, R10042002: what the Shop sells by name, a cosmetic or a bundle by its id.
  featuredCosmetics: "shop-featured-cosmetics",
  bundles: "shop-bundles",
  offersLoading: "shop-offers-loading",
  offersLoadError: "shop-offers-load-error",
  offersRetry: "shop-offers-retry",
  endsIn: "shop-featured-ends-in",
  offer: (id: string) => `shop-offer-${id}`,
  offerPrice: (id: string) => `shop-offer-price-${id}`,
  offerOwned: (id: string) => `shop-offer-owned-${id}`,
  offerApart: (id: string) => `shop-offer-apart-${id}`,
  offerDetail: "shop-offer-detail",
  offerPiece: (id: string) => `shop-offer-piece-${id}`,
  offerBuy: "shop-offer-buy",
  offerShortfall: "shop-offer-shortfall",
  offerError: "shop-offer-error",
  offerAsk: "shop-offer-ask",
  offerConfirm: "shop-offer-confirm",
  offerCancel: "shop-offer-cancel",
  // R3221000: the question a chase's Buy asks, and its two answers.
  chaseAsk: (id: string) => `shard-ask-${id}`,
  chaseConfirm: (id: string) => `shard-confirm-${id}`,
  chaseCancel: (id: string) => `shard-cancel-${id}`,
} as const;

/** R10188000: the most packs the detail's stage draws; a larger quantity is said by its number alone. */
export const STAGE_PACKS_MAX = 5;

/** A bought pack's flight into its kind's unopened count; `shop.css` reads it as `--shop-fly-ms`. */
export const SHOP_FLY_MS = 600;

/** R10042001: how soon a refused read of the offers is tried again once the featured items are due to change. */
export const OFFERS_RETRY_MS = 30_000;

/** R10042001: the soonest an answer has the offers read again, so one that lands as the period turns asks once more. */
export const OFFERS_REREAD_MIN_MS = 1_000;

export function shopPacks(): string[] {
  return [GLOBAL_PACK_NAME, ...SHIPPED_SETS];
}

/**
 * R10187000: the shelf's rows, one per set family: a set with its `+` and `++` sets, which `SHIPPED_SETS` need not
 * list side by side. Families stand in the order they first shipped, so the global pack's leads.
 */
export function packRows(): { set: string; packs: string[] }[] {
  const rows = new Map<string, string[]>();
  for (const pack of shopPacks()) {
    const set = pack.replaceAll("+", "");
    rows.set(set, [...(rows.get(set) ?? []), pack]);
  }
  return [...rows].map(([set, packs]) => ({ set, packs }));
}

export function withBought(unopened: PacksResponse["unopened"], bought: BoughtPackResponse): PacksResponse["unopened"] {
  const counts = new Map(unopened.map((entry) => [entry.pack, entry.count]));
  counts.set(bought.pack, bought.unopened);
  return shopPacks()
    .filter((pack) => (counts.get(pack) ?? 0) > 0)
    .map((pack) => ({ pack, count: counts.get(pack) ?? 0 }));
}

/**
 * R3211000: both bars as the opening's answer settled them. The held counts and next step stay as read: the
 * answer lacks them and the server decides them (rule 7), so the page reads them once when the scene closes.
 */
export function withOpeningBars(bars: TokenBarsResponse, opening: OpeningBarsAnswer): TokenBarsResponse {
  return {
    ...bars,
    cardBar: { points: opening.card.after, size: opening.card.size },
    cosmeticBar: { points: opening.cosmetic.after, size: opening.cosmetic.size },
  };
}

export function shardFull(bar: { points: number; size: number }): boolean {
  return bar.points >= bar.size;
}

export function shortfallOf(price: number, jlore: number): number {
  return Math.max(0, price - jlore);
}

/** How many packs `jlore` covers at `price` each (#5819): none below one pack's price. */
export function affordableCount(jlore: number, price: number): number {
  if (price <= 0) return 0;
  return Math.max(0, Math.floor(jlore / price));
}

/** How many packs one buy may take (#5819): the server's cap, and no more than the wallet covers. */
export function buyCap(jlore: number, price: number): number {
  return Math.min(PACKS_BUY_MAX, affordableCount(jlore, price));
}

/** Pins a wanted count into `1..=max(cap, 1)` (#5819): the stepper never leaves a quantity. */
export function clampCount(wanted: number, cap: number): number {
  return Math.min(Math.max(Math.floor(wanted), 1), Math.max(cap, 1));
}

export function quantitiesOf(collection: CollectionResponse): Map<string, number> {
  return new Map(collection.entries.map((entry) => [entry.cardId, entry.quantity]));
}

/** No token unlocks a card owned at `MAX_COPIES` again. */
export function ownsMax(cardId: string, quantities: Map<string, number>): boolean {
  return (quantities.get(cardId) ?? 0) >= MAX_COPIES;
}

/**
 * The server's `choice_of`: a full art fits its own card alone (R1313000), a version or augment each card it is
 * offered (R2725001), any other per-card kind every card owned at `MAX_COPIES`; null for an account cosmetic.
 */
export function fittingCards(cosmetic: RegistryCosmetic, quantities: Map<string, number>): string[] | null {
  if (!isPerCardKind(cosmetic.kind)) return null;
  if (cosmetic.card !== undefined) return ownsMax(cosmetic.card, quantities) ? [cosmetic.card] : [];
  const offered = isOfferedId(cosmetic.id);
  const fits: string[] = [];
  for (const [cardId, quantity] of quantities) {
    if (quantity >= MAX_COPIES && CATALOG[cardId] !== undefined && (!offered || offeredOn(cosmetic.id, cardId))) fits.push(cardId);
  }
  return fits;
}

/**
 * Whether the account already owns a cosmetic there: on the card (R2725002: a retired full art's row owning
 * what it implies), or on the account.
 */
export function ownedThere(cosmeticId: string, cardId: string | null, owned: OwnedCosmeticsResponse): boolean {
  return cardId === null
    ? owned.account.includes(cosmeticId)
    : owned.cards.some((held) => held.cardId === cardId && (held.cosmeticId === cosmeticId || impliedBy(held.cosmeticId).includes(cosmeticId)));
}

/**
 * R3015004: whether `cosmeticId` is a next level on `cardId`, every level below it owned there (anything but a
 * level always is; the server's `is_next`).
 */
export function nextThere(cosmeticId: string, cardId: string, owned: OwnedCosmeticsResponse): boolean {
  return isNextLevel(cosmeticId, cardId, (card, id) => ownedThere(id, card, owned));
}

/**
 * R3015004: whether the Chase Shard may buy `cosmeticId` on `cardId`: the account does not own it there, and it
 * is next there.
 */
export function buyableThere(cosmeticId: string, cardId: string, owned: OwnedCosmeticsResponse): boolean {
  return !ownedThere(cosmeticId, cardId, owned) && nextThere(cosmeticId, cardId, owned);
}

/**
 * The cosmetics a full Chase Shard bar buys: a chase, Legendary or Mythic (R1333000), never earned-only
 * (R3335002): not the Jlorious card back and Starship (R2755000, R3335003) or a Fleet track reward (R3335001); nor
 * a retired full art (R2725000) or augment (R3015000); unowned, a per-card one for a card it owns where it is a
 * next level (R3015004; the server's `buy_chase_once`).
 */
export function chaseCandidates(
  owned: OwnedCosmeticsResponse,
  quantities: Map<string, number>,
  registry: readonly RegistryCosmetic[] = REGISTRY,
): RegistryCosmetic[] {
  return registry.filter((cosmetic) => {
    if (cosmetic.default || cosmetic.starter || cosmetic.kind === "fullArt" || cosmetic.kind === "augment") return false;
    if (earnedOnly(cosmetic) || cosmeticTier(cosmetic.rarity) < cosmeticTier("Legendary")) return false;
    const fits = fittingCards(cosmetic, quantities);
    if (fits === null) return !owned.account.includes(cosmetic.id);
    return fits.some((cardId) => buyableThere(cosmetic.id, cardId, owned));
  });
}

export function nextStepWords(step: CosmeticTokenStep): string {
  switch (step) {
    case "rare":
      return t("Rare token");
    case "epic":
      return t("Epic token");
    case "legendary":
      return t("Legendary token");
    case "cosmeticPack":
      return t("Cosmetic pack");
  }
}

/** What a cosmetic sold by name is, for its tile and a bundle's list. */
export function offeredKindWords(cosmeticId: string): string {
  switch (REGISTRY.find((cosmetic) => cosmetic.id === cosmeticId)?.kind) {
    case "portrait":
      return t("Hero");
    case "emote":
      return t("Emote");
    case "profilePicture":
      return t("Picture");
    case "profileFrame":
      return t("Frame");
    case "table":
      return t("Playmat");
    case "field":
      return t("Backdrop");
    case "cardBack":
      return t("Card back");
    default:
      return t("Cosmetic");
  }
}

/** The registry's rarity, or null for an id this build does not know. */
export function rarityOf(cosmeticId: string): CosmeticRarity | null {
  return REGISTRY.find((cosmetic) => cosmetic.id === cosmeticId)?.rarity ?? null;
}

/**
 * What a cosmetic pack slot became, as the server decided it: a new cosmetic by name, else the card
 * packs' duplicate sentence (R1306001 spends a slot into both token bars), saying `points`, the slot's
 * `slotPoints`, which it added to each bar (R1953000).
 */
export function cosmeticSlotOutcome(slot: CosmeticSlot, points: number): string {
  switch (slot.grant.kind) {
    case "cosmetic":
      return t("New cosmetic: {name}", { name: cosmeticName(slot.grant.cosmeticId) });
    case "bars":
      return t("Duplicate: +{card} card token bar, +{cosmetic} cosmetic token bar", {
        card: formatNumber(points),
        cosmetic: formatNumber(points),
      });
  }
}

export { cosmeticName };
