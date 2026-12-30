// Fixture responses for the shop's tests (#1309). No number a test reads is a shipped one, so one found on
// screen is the response's value, not a copy of the server's config.

import { CATALOG } from "@jackioh/cards";

import type {
  CollectionResponse,
  CosmeticPacksResponse,
  OpenedCosmeticPackResponse,
  OwnedCosmeticsResponse,
  ShopResponse,
  TokenBarsResponse,
  WalletResponse,
} from "../net/api.ts";

/** 37 Jlore, short of every pack's price. */
export function walletInfo(): WalletResponse {
  return { jlore: 37 };
}

/** The card bar one point from full. */
export function tokenBars(): TokenBarsResponse {
  return {
    cardBar: { points: 149, size: 150 },
    cosmeticBar: { points: 30, size: 150 },
    nextStep: "epic",
    tokens: { card: 1, cosmeticRare: 1, cosmeticEpic: 0, cosmeticLegendary: 0, cosmeticPack: 1 },
  };
}

/** None of them the shipped tables'. */
function cosmeticPackOdds(): CosmeticPacksResponse["odds"] {
  return {
    slot: { common: 0.5, rare: 0.3, epic: 0.15, legendary: 0.04, mythic: 0.01 },
    flooredSlot: { common: 0, rare: 0, epic: 0.9, legendary: 0.08, mythic: 0.02 },
    kinds: { hero: 0.07, emote: 0.11, picture: 0.05, frame: 0.04 },
    flooredKinds: { hero: 0.21, emote: 0.31, picture: 0.13, frame: 0 },
    levelSkip: 0.03,
  };
}

/** The shard bar one pack short of full. */
export function cosmeticPacksInfo(): CosmeticPacksResponse {
  return { price: 70, shardBar: { points: 19, size: 20 }, unopened: 2, odds: cosmeticPackOdds() };
}

export function cosmeticPacksFull(): CosmeticPacksResponse {
  return { price: 70, shardBar: { points: 20, size: 20 }, unopened: 1, odds: cosmeticPackOdds() };
}

/** One item for each of the featured section's kinds, the frame owned; Gary's bundle whole, Shredder's with two pieces owned. */
export function shopInfo(over: Partial<ShopResponse> = {}): ShopResponse {
  return {
    jlore: 5000,
    endsInMs: 100_800_000,
    featured: [
      { cosmeticId: "portrait-yile", price: 940, owned: false },
      { cosmeticId: "emote-crown", price: 310, owned: false },
      { cosmeticId: "picture-crown", price: 520, owned: false },
      { cosmeticId: "frame-ink", price: 230, owned: true },
      { cosmeticId: "table-marble", price: 240, owned: false },
    ],
    bundles: [
      {
        bundleId: "bundle-gary",
        pieces: [
          { cosmeticId: "portrait-gary", price: 101, owned: false },
          { cosmeticId: "picture-dice", price: 102, owned: false },
          { cosmeticId: "frame-ink", price: 103, owned: false },
          { cosmeticId: "emote-gary-wink", price: 104, owned: false },
          { cosmeticId: "emote-dice", price: 105, owned: false },
        ],
        price: 515,
        apart: 900,
      },
      {
        bundleId: "bundle-shredder",
        pieces: [
          { cosmeticId: "portrait-shredder", price: 101, owned: true },
          { cosmeticId: "picture-drone", price: 102, owned: false },
          { cosmeticId: "frame-circuit", price: 203, owned: false },
          { cosmeticId: "emote-shredder-beep", price: 104, owned: true },
        ],
        price: 305,
        apart: 610,
      },
    ],
    prices: { epic: 310, legendary: 520, mythic: 940 },
    bundlePercent: 65,
    periodDays: 3,
    ...over,
  };
}

/** Quantity 1 being `MAX_COPIES`; `core-051-1` (a token) is listed so a test can prove the picker skips it. */
export function collectionOf(
  over: Partial<CollectionResponse> = {},
): CollectionResponse {
  return {
    catalogVersion: "test",
    entries: [
      { cardId: "core-001", quantity: 1 },
      { cardId: "core-004", quantity: 1 },
      { cardId: "core-051-1", quantity: 1 },
    ],
    ...over,
  };
}

/** Every catalog card at `MAX_COPIES` but `free`, so a browse pane draws a few faces whatever the catalog holds. */
export function collectionOwningAllBut(...free: string[]): CollectionResponse {
  return {
    catalogVersion: "test",
    entries: Object.keys(CATALOG)
      .filter((id) => !free.includes(id))
      .map((cardId) => ({ cardId, quantity: 1 })),
  };
}

/** Gary's full art on `core-004`, and the `table-felt` playmat. */
export function ownedCosmeticsOf(
  over: Partial<OwnedCosmeticsResponse> = {},
): OwnedCosmeticsResponse {
  return {
    cards: [{ cardId: "core-004", cosmeticId: "full-art-gary-the-gambler" }],
    account: ["table-felt"],
    ...over,
  };
}

/** The shard bar to full; the spent slot adds 4 points to both token bars without filling either (R1953000). */
export function openedCosmeticPack(): OpenedCosmeticPackResponse {
  return {
    slots: [
      {
        rarity: "Epic",
        grant: {
          kind: "cosmetic",
          cosmeticId: "full-art-mr-vanilla",
          cosmeticRarity: "Epic",
          cardId: "core-008",
          cardGranted: true,
        },
      },
      {
        rarity: "Common",
        grant: {
          kind: "cosmetic",
          cosmeticId: "table-wood",
          cosmeticRarity: "Common",
          cardId: null,
          cardGranted: false,
        },
      },
      { rarity: "Rare", grant: { kind: "bars" } },
    ],
    shardBefore: 19,
    shardBar: { points: 20, size: 20 },
    unopened: 1,
    bars: {
      card: { before: 3, after: 7, size: 12, pays: 0 },
      cosmetic: { before: 5, after: 9, size: 30, pays: 0 },
      cosmeticPaid: [],
      slotPoints: [0, 0, 4],
    },
  };
}
