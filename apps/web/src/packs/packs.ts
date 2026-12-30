// The pack-opening scene's model (#1308, §14.3, §14.4): constants, test ids and pure helpers for the scene,
// the pack object and the odds and pity the Purchases page shows (#1651).
//
// EVERY NUMBER SHOWN COMES FROM THE SERVER (rule 7): nothing here rolls, counts or decides, and the
// constants below are timings and looks, never a rate. A pack has no `PlayerView`, so the scene draws
// `CardFace` and mounts the fx director itself (`PackOpening.tsx`), over the cues built here.

import { CATALOG } from "@jackioh/cards";
import { GLOBAL_PACK_NAME, PACK_SLOTS } from "@jackioh/server-config";
import { SHIPPED_SETS, type PrintedRarity } from "@jackioh/shared";

import { getAudioEngine } from "../audio/engine.ts";
import { raysCue, tid, tunedBurst, type BurstTuning } from "../fx/build.ts";
import { FX_MAX_PARTICLE_LIFE_MS } from "../fx/constants.ts";
import { PARTICLE_PRESETS } from "../fx/presets.ts";
import type { FxCue, FxPreset, FxProjectileCue } from "../fx/types.ts";
import type { HapticMoment } from "../haptics/haptics.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { CollectionResponse, OpenedPackResponse, PackSlot, PacksResponse } from "../net/api.ts";
import { cosmeticName, quantitiesOf } from "../shop/shop.ts";
import { type CosmeticRarity } from "../wire/generated/cosmetics.ts";

export const PACK_TEAR_MS = 900;
export const PACK_TEAR_COMMIT_FRACTION = 0.6;
export const PACK_TEAR_FEEDBACK_STEP = 0.1;
export const PACK_TEAR_SPRING_MS = 180;
export const PACK_TEAR_SHIVER_MS = 240;
export const PACK_TEAR_SHIVER_PX = 2;
export const PACK_HOLD_MS = 600;
/** R5573000: how long a Legendary card is held: about 1.5× the Epic hold. */
export const PACK_HOLD_LEGENDARY_MS = 900;
/** R5573000: how long a Mythic card is held: 2× the Epic hold. */
export const PACK_HOLD_MYTHIC_MS = 1200;
/** R5573000: how often a running hold reports its charge and sounds a riser grain. */
export const PACK_CHARGE_TICK_MS = 60;
/** R5573000: the scale of a canceled hold's settle, which the sheet runs on `--motion-fast`. */
export const PACK_CHARGE_SETTLE_MS = 150;
/** R5570000: the stagger between one haul face dealing in and the next; reduced motion has none. */
export const PACK_HAUL_STAGGER_MS = 60;
/** R5570000: the most haul faces that deal in one at a time; every later face arrives with the last of them. */
export const PACK_HAUL_STAGGER_FACES = 15;
/** R5573000: how far a fully charged back shakes side to side (`--pack-charge-shake-px`). */
export const PACK_CHARGE_SHAKE_PX = 3;
/** R5573000: how much a fully charged back grows (`--pack-charge-scale`). */
export const PACK_CHARGE_SCALE = 0.08;
/**
 * R5573000: the upper bound of one charge riser grain. The SFX entry keeps the same bound as a
 * literal (sfx.ts imports no scene modules), and the audio suite holds the two equal.
 */
export const PACK_CHARGE_GRAIN_MS = 150;
export const PACK_FLIP_MS = 350;
/**
 * R10191000: a Rare turned by hand charges, turns inside a cloud of sparks, and cools from white-hot,
 * over these four phases, which sum to `PACK_RARE_TURN_MS`. The sheet reads each through its own custom
 * property; a Common keeps the plain `PACK_FLIP_MS` flip.
 */
export const PACK_RARE_CHARGE_MS = 150;
export const PACK_RARE_EDGE_MS = 150;
export const PACK_RARE_FACE_MS = 200;
export const PACK_RARE_COOL_MS = 200;
/** R10191000: the whole Rare turn, the four phases above end to end. */
export const PACK_RARE_TURN_MS = 700;
/** R10191000: the Rare burst waits until the face turns in, so the turn happens inside its cloud of sparks. */
export const PACK_RARE_BURST_DELAY_MS = PACK_RARE_CHARGE_MS + PACK_RARE_EDGE_MS;
/** R10191000: how long an Open all's heap holds before it deals into the haul. */
export const PACK_HEAP_MS = 900;
/** R10191000: the most decorative backs an Open all's heap draws. */
export const PACK_HEAP_CARDS = 15;
/** R10191000: how much every face-down back grows under the pointer or focus; Epic and above keep their lift too. */
export const PACK_SLOT_HOVER_SCALE = 1.04;
/** R10189000: how long the altar's light takes to drain once a pack is placed (`--pack-altar-drain-ms`). */
export const PACK_ALTAR_DRAIN_MS = 400;
/** R10189000: how long a placed pack rests, from the placing, before its tear plays; a slower answer lengthens it. */
export const PACK_ALTAR_REST_MS = 1000;
/** R10189000: how far a pressed pack moves before the press is a drag and not a tap. */
export const PACK_LIFT_SLOP_PX = 8;
/** R10189000: one card's flight from the altar to its place, and the gap between one leaving and the next. */
export const PACK_DEAL_FLIGHT_MS = 450;
export const PACK_DEAL_STAGGER_MS = 60;
/** R10189000: when the last card has landed: the Legendary flare and the token bars wait for it. */
export const PACK_DEAL_MS = PACK_DEAL_FLIGHT_MS + PACK_DEAL_STAGGER_MS * (PACK_SLOTS - 1);
/** R10189000: how long the cards take to whiten and dissolve once the player is done with them. */
export const PACK_DISSOLVE_MS = 500;
/** R10189000: the motes left where a pack was picked up. */
export const PACK_MOTES: BurstTuning = { count: 14, power: 0.45 };
/** R5571000: how long a NEW stamp takes to slam onto a flipped card. */
export const PACK_STAMP_MS = 300;
/** R5571000: how large a NEW stamp starts before it slams down (`--pack-stamp-from`). */
export const PACK_STAMP_FROM_SCALE = 2.2;
export const PACK_RAYS_MS = 1200;
/** R5572000: how long the torn seam's Mythic light takes to breathe in and out. */
export const PACK_TEARGLOW_SWEEP_MS = 1600;
/** R5569000: how far a sealed Epic-or-better back lifts under the pointer or focus. */
export const PACK_SLOT_LIFT_PX = 4;
/** R5569000: how long a sealed back's lift takes. */
export const PACK_SLOT_LIFT_MS = 150;
/** R5569000: how far a sealed back's rim glow reaches, by its rolled rarity. */
export const PACK_SLOT_GLOW_RARE_PX = 8;
export const PACK_SLOT_GLOW_EPIC_PX = 12;
export const PACK_SLOT_GLOW_LEGENDARY_PX = 16;
export const PACK_SLOT_GLOW_MYTHIC_PX = 20;
/** R5569000: how long a sealed Mythic back's prismatic edge takes to sweep. */
export const PACK_MYTHIC_SWEEP_MS = 2400;
/** R5569000: the cue a sealed Legendary or Mythic back hums under the pointer. */
export const PACK_HUM_SFX = "packHum" as const;
/** R5571000: the cue a NEW stamp slams with. */
export const PACK_STAMP_SFX = "packStamp" as const;
export const PACK_TILT_DEG = 8;
/** How many offset layers a held-packs tray stack may show; the count label says the rest (#5820). */
export const PACK_TRAY_DEPTH_MAX = 3;
export const COSMETIC_PACK = "cosmetic";
/** The dungeon run's reward packs (#3588). */
export const DUNGEON_ENEMY_PACK = "dungeon-enemy";
export const DUNGEON_BOSS_PACK = "dungeon-boss";
export const DUNGEON_RANDOM_PACK = "dungeon-random";
export const DUNGEON_FILTER_PACK = "dungeon-filter";
export const PACK_ODDS_DECIMALS = 1;

export const RARITY_ORDER: readonly PrintedRarity[] = ["Common", "Rare", "Epic", "Legendary", "Mythic"];

export const ODDS_RARITIES = [
  { key: "common", rarity: "Common" },
  { key: "rare", rarity: "Rare" },
  { key: "epic", rarity: "Epic" },
  { key: "legendary", rarity: "Legendary" },
  { key: "mythic", rarity: "Mythic" },
] as const;

/** R1580000: the rarities pity counts (§14.4), lowest first, keyed as the server's counters are. */
export const PITY_RARITIES = [
  { key: "epic", rarity: "Epic" },
  { key: "legendary", rarity: "Legendary" },
  { key: "mythic", rarity: "Mythic" },
] as const;

export const PACK_BURSTS: Readonly<Record<"Rare" | "Epic" | "Legendary" | "Mythic", BurstTuning>> = {
  Rare: { count: 18, power: 0.9 },
  Epic: { count: 30, power: 1.1 },
  Legendary: { count: 48, power: 1.3 },
  Mythic: { count: 60, power: 1.5 },
};

/** R10190000: how fast a burst's fastest particles leave the pack (CSS px per second), and the least its largest measure. */
export const PACK_BURST_SPEED = 1100;
export const PACK_BURST_SIZE_PX = 40;

/**
 * R10190000: one throw of a pack's burst: the fx preset it flies as, the set's own colors over the
 * preset's palette (hot first), and its share of the burst's count. A pack's burst is one or two throws, so lava reads beside stone and tendrils beside slime, while a new set needs
 * only its entry here. Style only, never an asset: the colors follow `docs/art-direction/direction.json`'s
 * `looks`, and the presets are the effects layer's own vocabulary.
 */
export type PackBurstThrow = { preset: FxPreset; colors: readonly string[]; count: number };

/** R10190000: a pack's burst, in its set's look; `packBurstCues` throws it past the pack's edges. */
export type PackBurst = { throws: readonly [PackBurstThrow, ...PackBurstThrow[]] };

/**
 * R10190000: every pack that opens has a burst entry: each set that ships in its own look, the
 * global pack, the cosmetic pack and the four dungeon packs. At every intensity a burst fits the phone's
 * particle cap (`FX_PARTICLE_CAP_MOBILE`) whole, and it sheds as every burst does (R3351000).
 */
export const PACK_BURST_BY_PACK: Readonly<Record<string, PackBurst>> = {
  Core: {
    throws: [
      { preset: "shard", colors: ["#dff4ff", "#7cc8ff", "#2e7fd9"], count: 48 },
      { preset: "sparkle", colors: ["#ffffff", "#c4f6ff", "#7cc8ff"], count: 35 },
    ],
  },
  Classic: {
    throws: [
      { preset: "ember", colors: ["#ffc04d", "#ff5a1f", "#8a6a4a"], count: 45 },
      { preset: "dust", colors: ["#d8c6a2", "#b39c77", "#8a6a4a"], count: 38 },
    ],
  },
  "Classic+": {
    throws: [
      { preset: "fire", colors: ["#ffd24a", "#ff7a1a", "#e8401c"], count: 45 },
      { preset: "dust", colors: ["#efe2c6", "#b39c77", "#6d6d75"], count: 38 },
    ],
  },
  Meditative: {
    throws: [
      { preset: "crumb", colors: ["#efe6d0", "#d9c9a8", "#3a332b"], count: 48 },
      { preset: "smoke", colors: ["#8c8c94", "#3a332b", "#c8322b"], count: 29 },
    ],
  },
  "Meditative+": {
    throws: [
      { preset: "crumb", colors: ["#f2ead8", "#d9c9a8", "#2e2a24"], count: 48 },
      { preset: "dust", colors: ["#efe2c6", "#4a4438", "#c8322b"], count: 29 },
    ],
  },
  Stinkyscape: {
    throws: [
      { preset: "void", colors: ["#a26bff", "#3d1f66", "#1a0f2e"], count: 45 },
      { preset: "poison", colors: ["#86dd6e", "#4fae4a", "#8a5cc2"], count: 38 },
    ],
  },
  "Training Grounds": {
    throws: [
      { preset: "crumb", colors: ["#d9a066", "#a86b32", "#7a4a22"], count: 45 },
      { preset: "leaf", colors: ["#e0c34a", "#7cc843", "#3f8f2a"], count: 32 },
    ],
  },
  "Stinkyscape+": {
    throws: [
      { preset: "circuit", colors: ["#e8fdff", "#5ef0ff", "#38ff9c"], count: 45 },
      { preset: "spark", colors: ["#ffffff", "#fff0c0", "#5ef0ff"], count: 32 },
    ],
  },
  "Felinors vs Humans": {
    throws: [
      { preset: "fire", colors: ["#ffd24a", "#ff9a2e", "#e8401c"], count: 45 },
      { preset: "frost", colors: ["#c4f6ff", "#7fb2ff", "#2e4a7a"], count: 35 },
    ],
  },
  "Stinkyscape++": {
    throws: [
      { preset: "shard", colors: ["#efe6ff", "#a26bff", "#63d2ff"], count: 48 },
      { preset: "prismatic", colors: ["#c28bff", "#6bc7ff", "#ff7aa8"], count: 35 },
    ],
  },
  Vainglorious: {
    throws: [
      { preset: "fire", colors: ["#ffc04d", "#ff7a1a", "#c8322b"], count: 45 },
      { preset: "shard", colors: ["#c4f6ff", "#5ef0ff", "#2e7fd9"], count: 35 },
    ],
  },
  "Vainglorious+": {
    throws: [
      { preset: "ember", colors: ["#ff9a2e", "#ff5a1f", "#7a1f2b"], count: 45 },
      { preset: "shard", colors: ["#c4f6ff", "#63d2ff", "#1f3a5f"], count: 35 },
    ],
  },
  [GLOBAL_PACK_NAME]: {
    throws: [
      { preset: "prismatic", colors: ["#ecd6ff", "#b784ff", "#63d2ff"], count: 48 },
      { preset: "sparkle", colors: ["#ffffff", "#ecd6ff", "#7c52ff"], count: 35 },
    ],
  },
  [COSMETIC_PACK]: {
    throws: [
      { preset: "confetti", colors: ["#ffc2e6", "#ff8ad0", "#a04880"], count: 48 },
      { preset: "sparkle", colors: ["#ffffff", "#ffc2e6", "#ff8ad0"], count: 35 },
    ],
  },
  [DUNGEON_ENEMY_PACK]: {
    throws: [
      { preset: "blood", colors: ["#ff8a96", "#d4142f", "#8f0a1f"], count: 45 },
      { preset: "ember", colors: ["#ffe08a", "#ff9a2e", "#ff5a1f"], count: 35 },
    ],
  },
  [DUNGEON_BOSS_PACK]: {
    throws: [
      { preset: "gold", colors: ["#ffd54a", "#e0a800", "#c8322b"], count: 48 },
      { preset: "fire", colors: ["#fff3b0", "#ffc04d", "#e8401c"], count: 38 },
    ],
  },
  [DUNGEON_RANDOM_PACK]: {
    throws: [
      { preset: "frost", colors: ["#c4f6ff", "#5fb6ff", "#2e7fd9"], count: 45 },
      { preset: "sparkle", colors: ["#ffffff", "#c4f6ff", "#5fb6ff"], count: 32 },
    ],
  },
  [DUNGEON_FILTER_PACK]: {
    throws: [
      { preset: "dust", colors: ["#efe2c6", "#b39c77", "#8a6a4a"], count: 45 },
      { preset: "gold", colors: ["#fff4c2", "#ffd54a", "#e0a800"], count: 32 },
    ],
  },
};

/** R10190000: the ids of every pack that opens: each set that ships, the global, cosmetic and dungeon packs. */
export function burstPacks(): string[] {
  return [GLOBAL_PACK_NAME, ...SHIPPED_SETS, COSMETIC_PACK, DUNGEON_ENEMY_PACK, DUNGEON_BOSS_PACK, DUNGEON_RANDOM_PACK, DUNGEON_FILTER_PACK];
}

/** R10190000: the part of a pack object that swells, so a burst anchored to it starts from the swollen pack's edge. */
export function packWrapTestid(testid: string): string {
  return `${testid}-wrap`;
}

/**
 * R10190000: when in a tear of `tearMs` its burst is thrown: as the swollen pack gives way, and early enough that
 * the longest-lived particle is out by the time the last card lands.
 */
export function packBurstDelayMs(tearMs: number): number {
  return Math.max(0, tearMs + PACK_DEAL_MS - FX_MAX_PARTICLE_LIFE_MS);
}

/**
 * R10190000: a pack's burst for its tear of `tearMs`: one throw per entry, outward from the edge of the swollen pack
 * (`ring`), every preset brought up to one speed and one least size, so slow slime clears the pack as shards do.
 * Empty when the pack has no entry; the coverage test fails on one, so a new set needs only its entry above.
 */
export function packBurstCues(pack: string, testid: string, intensity: number, tearMs: number): FxCue[] {
  const burst = PACK_BURST_BY_PACK[pack];
  if (burst === undefined) return [];
  const at = tid(packWrapTestid(testid));
  const delayMs = packBurstDelayMs(tearMs);
  return burst.throws.map((thrown) => {
    const { speed, size } = PARTICLE_PRESETS[thrown.preset];
    return {
      ...tunedBurst(intensity, thrown.preset, at, "ring", delayMs, { count: thrown.count, power: PACK_BURST_SPEED / speed[1] }),
      scale: Math.max(1, PACK_BURST_SIZE_PX / size[1]),
      colors: thrown.colors,
    };
  });
}

export const packTestid = {
  panel: "packs-panel",
  loading: "packs-loading",
  loadError: "packs-load-error",
  retry: "packs-retry",
  odds: "packs-odds",
  oddsRow: (key: string) => `packs-odds-${key}`,
  pity: (key: string) => `packs-pity-${key}`,
  pityLine: "packs-pity-line",
  pityPanel: "packs-pity-panel",
  duplicate: "packs-duplicate",
  none: "packs-none",
  heldRow: (pack: string) => `packs-held-${pack}`,
  /** The held-packs tray (#5820, part of #5816). */
  tray: "packs-tray",
  trayEntry: "packs-tray-entry",
  stack: (pack: string) => `packs-stack-${pack}`,
  trayClose: "packs-tray-close",
  open: (pack: string) => `packs-open-${pack}`,
  openAll: (pack: string) => `packs-open-all-${pack}`,
  scene: "pack-scene",
  /** R3349000: the Mythic pull's takeover, the pack torn open into the full-screen view with its own art. */
  takeover: "pack-takeover",
  error: "pack-error",
  slots: "pack-slots",
  skipAll: "pack-skip-all",
  next: "pack-next",
  close: "pack-close",
  fx: "pack-fx",
  pack: "pack",
  /** R10189000: the room: its altar, and its own tray, apart from the Shop's, which stays mounted behind. */
  room: "pack-room",
  altar: "pack-altar",
  altarEmpty: "pack-altar-empty",
  roomSpot: "pack-room-spot",
  roomCount: "pack-room-count",
  roomStack: (pack: string) => `pack-room-stack-${pack}`,
  roomShop: "pack-room-shop",
  done: "pack-done",
  object: "pack-object",
  tear: "pack-object-tear",
  bars: "pack-bars",
  slot: (index: number) => `pack-slot-${String(index)}`,
  /** R5570000: the haul screen an Open all ends on, its tally, its skip control and its faces. */
  haul: "pack-haul",
  /** R10191000: the heap an Open all lands as first, and the total it carries in front. */
  heap: "pack-heap",
  heapTotal: "pack-heap-total",
  haulTally: "pack-haul-tally",
  skipHaul: "pack-skip-haul",
  haulSlot: (index: number) => `pack-haul-slot-${String(index)}`,
  flip: (index: number) => `pack-slot-${String(index)}-flip`,
  /** R5573000: the layer inside a sealed back that the hold shakes and settles. */
  charge: (index: number) => `pack-slot-${String(index)}-charge`,
  outcome: (index: number) => `pack-slot-${String(index)}-outcome`,
  /** R5571000: a new card's NEW stamp on its flipped face. */
  stamp: (index: number) => `pack-slot-${String(index)}-stamp`,
  /** R5571000: the set progress lines under the slots. */
  progress: "pack-progress",
  progressLine: (set: string) => `pack-progress-${set}`,
  equip: (index: number) => `pack-slot-${String(index)}-equip`,
  /** R3015003: a slot's line saying an out-of-order pull granted the levels below its level too. */
  below: (index: number) => `pack-slot-${String(index)}-below`,
} as const;

export function percent(rate: number): string {
  return `${String(Number((rate * 100).toFixed(PACK_ODDS_DECIMALS)))}%`;
}

export function bestRarity(slots: readonly PackSlot[]): PrintedRarity {
  return slots.reduce<PrintedRarity>(
    (best, slot) => (RARITY_ORDER.indexOf(slot.rarity) > RARITY_ORDER.indexOf(best) ? slot.rarity : best),
    "Common",
  );
}

export function holdsToFlip(rarity: PrintedRarity): boolean {
  return RARITY_ORDER.indexOf(rarity) >= RARITY_ORDER.indexOf("Epic");
}

/** R5573000: how long a hold lasts for a rarity, or null when the card turns at once. */
export function holdMsFor(rarity: PrintedRarity): number | null {
  switch (rarity) {
    case "Epic":
      return PACK_HOLD_MS;
    case "Legendary":
      return PACK_HOLD_LEGENDARY_MS;
    case "Mythic":
      return PACK_HOLD_MYTHIC_MS;
    default:
      return null;
  }
}

export function packName(pack: string): string {
  if (pack === GLOBAL_PACK_NAME) return t("Global pack");
  if (pack === COSMETIC_PACK) return t("Cosmetic pack");
  if (pack === DUNGEON_ENEMY_PACK) return t("Enemy pack");
  if (pack === DUNGEON_BOSS_PACK) return t("Boss pack");
  if (pack === DUNGEON_RANDOM_PACK) return t("Random pack");
  if (pack === DUNGEON_FILTER_PACK) return t("Card pack");
  return t("{set} pack", { set: t(pack) });
}

/**
 * What a slot became, as the server decided it (R1301002). Every slot adds its `points`, the opening's
 * `slotPoints`, to each bar (R1953000, R1999000); only a spent duplicate, which grants nothing else, says them too.
 */
export function slotOutcome(slot: PackSlot, points: number): string {
  switch (slot.grant.kind) {
    case "card":
      return t("New card");
    case "cosmetic":
      return t("New cosmetic: {name}", { name: cosmeticName(slot.grant.cosmeticId) });
    case "bars":
      return t("Duplicate: +{card} card token bar, +{cosmetic} cosmetic token bar", { card: formatNumber(points), cosmetic: formatNumber(points) });
  }
}

/**
 * R5571000: one set's collection progress under the slots: the distinct non-token cards of the set owned when
 * the cards were dealt (`before`), where the flipped NEW cards move it (`after`), and the set's collectible
 * total. Presentation only (rule 7): it reads the collection snapshot and the server's slots.
 */
export type PackSetProgress = { set: string; before: number; after: number; total: number };

/**
 * R5571000: the sets' progress lines for an opening: one for a set pack's own set, one per set a global pack
 * pulled a card of, in catalog order. Empty when the collection is not in hand (the opening never waits on that
 * read). Unknown card ids are ignored. `MAX_COPIES` is 1, so a `card` grant is always the first copy.
 * R5626000: `earlier` is the batch's earlier openings' `card` `cardId`s, counted as owned in `before`.
 */
export function packProgress(
  collection: CollectionResponse | null,
  slots: readonly PackSlot[],
  flipped: ReadonlySet<number>,
  pack: string,
  earlier: readonly string[] = [],
): PackSetProgress[] {
  if (collection === null) return [];
  const quantities = quantitiesOf(collection);
  const granted = new Set(earlier);
  const owned = (cardId: string): boolean => (quantities.get(cardId) ?? 0) > 0 || granted.has(cardId);
  const defs = Object.values(CATALOG);
  const sets =
    pack === GLOBAL_PACK_NAME
      ? SHIPPED_SETS.filter((set) => slots.some((slot) => slot.grant.kind === "card" && CATALOG[slot.cardId]?.set === set))
      : [pack];
  return sets.map((set) => {
    const collectible = defs.filter((def) => def.set === set && !def.token);
    const before = collectible.filter((def) => owned(def.id)).length;
    const pulled = new Set<string>();
    slots.forEach((slot, index) => {
      if (slot.grant.kind !== "card" || !flipped.has(index)) return;
      const def = CATALOG[slot.cardId];
      if (def === undefined || def.set !== set) return;
      pulled.add(slot.cardId);
    });
    return { set, before, after: before + pulled.size, total: collectible.length };
  });
}

/** R5571000: a progress line's words, ticking up as each NEW card of its set flips. */
export function progressWords(line: PackSetProgress): string {
  return t("{set}: {before} → {after} / {total}", {
    set: t(line.set),
    before: formatNumber(line.before),
    after: formatNumber(line.after),
    total: formatNumber(line.total),
  });
}

export function withOpening(info: PacksResponse, opened: OpenedPackResponse): PacksResponse {
  return {
    ...info,
    pity: opened.pity,
    unopened: info.unopened
      .map((entry) => (entry.pack === opened.pack ? { ...entry, count: opened.unopened } : entry))
      .filter((entry) => entry.count > 0),
  };
}

export function playStinger(rarity: PrintedRarity): void {
  const audio = getAudioEngine();
  switch (rarity) {
    case "Common":
      audio.playSfx("sting");
      return;
    case "Rare":
      audio.playSfx("sting", { tier: "rare" });
      return;
    case "Epic":
      audio.playSfx("sting", { tier: "epic" });
      return;
    case "Legendary":
      audio.playSfx("entrance");
      return;
    case "Mythic":
      audio.playSfx("entrance", { mythic: true });
      return;
  }
}

/**
 * R5569000: a sealed Legendary or Mythic back's hum under the pointer or focus; any other rarity plays nothing.
 * `playSfx` is one-shot with no stop handle, so the caller's hover session bounds it.
 */
export function playPackHum(rarity: PrintedRarity): void {
  if (rarity !== "Legendary" && rarity !== "Mythic") return;
  getAudioEngine().playSfx(PACK_HUM_SFX);
}

/**
 * R5571000: the slam of a NEW stamp onto a flipped card. R10191000: a Rare's stamp waits for its turn
 * to cool, so the slam takes an optional delay.
 */
export function playStamp(delayMs = 0): void {
  if (delayMs > 0) getAudioEngine().playSfx(PACK_STAMP_SFX, undefined, delayMs);
  else getAudioEngine().playSfx(PACK_STAMP_SFX);
}

/** R5568000: one procedural parchment grain at a normalized point along the tracked tear. */
export function playTearGrain(progress: number, delayMs = 0): void {
  getAudioEngine().playSfx("tapParchment", { variation: progress }, delayMs);
}

/** R5568000: the bounded grains left after a tear commits, ending with its visual completion. */
export function playTearFinish(fromProgress: number): void {
  const lastStep = Math.round(1 / PACK_TEAR_FEEDBACK_STEP);
  for (let index = Math.floor((fromProgress + Number.EPSILON) / PACK_TEAR_FEEDBACK_STEP) + 1; index <= lastStep; index += 1) {
    const progress = Math.min(1, index * PACK_TEAR_FEEDBACK_STEP);
    playTearGrain(progress, (progress - fromProgress) * PACK_TEAR_MS);
  }
}

export const GRANT_BEFORE_MS = 700;
/** How long a variant-level grant reveal's wipe into the new level takes; `grantReveal.css` reads it as `--grant-wipe`. */
export const GRANT_WIPE_MS = 600;
/** How long a full-screen grant moment holds under `bigMoments` "short": half the takeover's hold (R2785000). */
export const GRANT_TAKEOVER_SHORT_MS = 500;
/** R10042003: a Mythic account cosmetic's arrival, longer than any other's wipe; `--grant-wipe` too. */
export const GRANT_MYTHIC_MS = 1600;
/** R10042003: a Mythic hero's entrance in a reveal, longer than the Collection's (`HERO_ENTRANCE_PREVIEW_MS`). */
export const GRANT_MYTHIC_ENTRANCE_MS = 3600;

/**
 * How a variant-level grant is staged, by the level's own rarity (R3349000, R1333000): Rare and Epic
 * play on the panel, Legendary dims it and grows the card in, Mythic takes the screen.
 */
export type GrantTreatment = "panel" | "grow" | "takeover";
export const GRANT_TREATMENT: Readonly<Record<CosmeticRarity, GrantTreatment>> = {
  Common: "panel",
  Rare: "panel",
  Epic: "panel",
  Legendary: "grow",
  Mythic: "takeover",
};

/** A chase buy takes the screen from Legendary up (R3349000); any other grant gets its own rarity's treatment. */
export function treatmentOf(rarity: CosmeticRarity, chase: boolean): GrantTreatment {
  if (rarity === "Mythic" || (chase && rarity === "Legendary")) return "takeover";
  return GRANT_TREATMENT[rarity];
}

/** R5570000: one face of the haul: the slot and where it sat, so ties keep pack order (opening index, then slot's). */
export type HaulEntry = { openingIndex: number; slotIndex: number; slot: PackSlot };

/**
 * R5570000: every slot of every opening of the batch, rarest first by `RARITY_ORDER`, ties in pack order.
 * Presentation only (rule 7): it orders the server's answers and never mutates them.
 */
export function haulEntries(openings: readonly OpenedPackResponse[]): HaulEntry[] {
  return openings
    .flatMap((opening, openingIndex) => opening.slots.map((slot, slotIndex) => ({ openingIndex, slotIndex, slot })))
    .sort(
      (a, b) =>
        RARITY_ORDER.indexOf(b.slot.rarity) - RARITY_ORDER.indexOf(a.slot.rarity) ||
        a.openingIndex - b.openingIndex ||
        a.slotIndex - b.slotIndex,
    );
}

/** R5570000: the haul's tally, counted from the openings the client already holds. */
export type HaulTally = { rarities: Record<PrintedRarity, number>; newCards: number; newCosmetics: number };

/**
 * R5570000: each rarity's count across all slots including zeros; `newCards` and `newCosmetics` count the `card`
 * and `cosmetic` grants; a `bars` grant counts toward its slot's rarity only. Presentation only (rule 7).
 */
export function haulTally(openings: readonly OpenedPackResponse[]): HaulTally {
  const rarities: Record<PrintedRarity, number> = { Common: 0, Rare: 0, Epic: 0, Legendary: 0, Mythic: 0 };
  let newCards = 0;
  let newCosmetics = 0;
  for (const opening of openings) {
    for (const slot of opening.slots) {
      rarities[slot.rarity] += 1;
      if (slot.grant.kind === "card") newCards += 1;
      else if (slot.grant.kind === "cosmetic") newCosmetics += 1;
    }
  }
  return { rarities, newCards, newCosmetics };
}

/**
 * Grants rarest last, ties keeping their order, so several grants at once reveal in that order while a
 * pack's own pulls keep the pack's (R3349000): only grant queues are sorted, never pack slots.
 */
export function orderGrantsRarestLast<T extends { rarity: CosmeticRarity }>(items: readonly T[]): T[] {
  return items
    .map((item, index) => ({ item, index }))
    .sort((a, b) => RARITY_ORDER.indexOf(a.item.rarity) - RARITY_ORDER.indexOf(b.item.rarity) || a.index - b.index)
    .map(({ item }) => item);
}

/** R10189000: the motes that mark where a pack was picked up. */
export function moteCues(testid: string, intensity: number): FxCue[] {
  return [tunedBurst(intensity, "sparkle", tid(testid), "area", 0, PACK_MOTES)];
}

/** R10189000: the altar scene's three sounds, the board's own: a pack picked up, placed, and put back. */
export function playAltar(sound: "pickUp" | "drop" | "returnToHand"): void {
  getAudioEngine().playSfx(sound);
}

/**
 * A Legendary pull's flare on its sealed tile: gold rays with a rising burst, played once the pack tears and
 * before any flip (R3349000).
 */
export function legendaryFlareCues(testid: string, intensity: number): FxCue[] {
  const at = tid(testid);
  return [raysCue(PACK_RAYS_MS, "legendary", at, 0), tunedBurst(intensity, "gold", at, "area", 0, PACK_BURSTS.Legendary)];
}

/**
 * R5572000: the slow light-ray fan behind a torn pack whose best pull is Legendary or Mythic; any other best
 * plays no cue.
 */
export function bestRaysCues(best: PrintedRarity, testid: string): FxCue[] {
  if (best !== "Legendary" && best !== "Mythic") return [];
  return [raysCue(PACK_RAYS_MS, best === "Legendary" ? "legendary" : "mythic", tid(testid), 0)];
}

/**
 * R5573000: the inward particles a running hold draws toward its slot, one short projectile per charge tick
 * (`PACK_CHARGE_TICK_MS`) in the reveal's own preset; Common and Rare never hold, so they play no cue. The caller
 * plays one per tick, so an early release stops emission with the interval; the flip keeps its own `revealCues` burst.
 */
export function chargeCues(rarity: PrintedRarity, testid: string, intensity: number): FxCue[] {
  if (holdMsFor(rarity) === null) return [];
  const preset = rarity === "Epic" ? "arcane" : rarity === "Legendary" ? "gold" : "prismatic";
  const cue: FxProjectileCue = {
    kind: "projectile",
    preset,
    from: tid(packTestid.scene),
    to: tid(testid),
    delayMs: 0,
    flightMs: PACK_CHARGE_TICK_MS,
    density: intensity,
  };
  return [cue];
}

/** R5573000: one rising riser grain at a normalized point along a running hold. */
export function playChargeRiser(progress: number): void {
  getAudioEngine().playSfx("packCharge", { variation: progress });
}

/** R5573000: the charge moment a hold opens with, by rarity; null when the card turns at once. */
export function chargeMomentFor(rarity: PrintedRarity): HapticMoment | null {
  switch (rarity) {
    case "Epic":
      return "packChargeEpic";
    case "Legendary":
      return "packChargeLegendary";
    case "Mythic":
      return "packChargeMythic";
    default:
      return null;
  }
}

export function revealCues(rarity: PrintedRarity, testid: string, intensity: number): FxCue[] {
  const at = tid(testid);
  switch (rarity) {
    case "Common":
      return [];
    case "Rare":
      // R10191000: the burst waits until the face turns in, so the Rare turns inside its cloud of sparks.
      return [tunedBurst(intensity, "sparkle", at, "area", PACK_RARE_BURST_DELAY_MS, PACK_BURSTS.Rare)];
    case "Epic":
      return [tunedBurst(intensity, "arcane", at, "area", 0, PACK_BURSTS.Epic)];
    case "Legendary":
      return [raysCue(PACK_RAYS_MS, "legendary", at, 0), tunedBurst(intensity, "gold", at, "area", 0, PACK_BURSTS.Legendary)];
    case "Mythic":
      return [raysCue(PACK_RAYS_MS, "mythic", at, 0), tunedBurst(intensity, "prismatic", at, "area", 0, PACK_BURSTS.Mythic)];
  }
}
