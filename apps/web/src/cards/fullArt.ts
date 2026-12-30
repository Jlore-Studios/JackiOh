// Full-art faces (R1017001, #1017): a card with a `fullArt` entry in the cosmetics registry (R2655001, #2655) prints its
// art across the whole face, no words; the Full-art cards setting turns it off. R1313000: where ownership decides
// (`FULL_ART_GATED`) only the viewer's own copy of an owned full art prints it (`FullArtOwned`), else all count as owned.
// R2655000: three tiers (`FullArtTier`); R2655002: a token in `fullArtTokens.json` prints its parent's. CLAUDE.md rule 7.
// R2723000: in the viewer's own hand it keeps only the cost gem and a Unit's attack and health (CardFace's `ownHand`).
// R2715000: a fourth, the Animated art (`animated-<slug>`, tier "Animated"), prints the normal face with its art moving
// (R2715001) and no full art; a pick of `true` still names the still Epic.
// R2725000: a face wears a look (versions.ts, `useCardLook`). The 21 still print full art by the setting alone; any
// other card wears a version only by its own pick. A retired full art's pick looks as it did (`tierOfLook` gives its
// tier back). R2940001: Alt full art prints the full-art layout as Full art does (`isFullBleed`), on any card it is
// offered. R3015005: the look is one level, the one a pick names (`levelOfPick`, an older shape mapped as the server
// maps it), worn where owned and offered, else the highest below it that is (`wornLevel`); R3015002: every full-art
// level prints the full-art layout (`wearsFullArt`, `isFullBleed`).
// R3046000: a board face prints full art too, a Unit's `MinionFace` and a face-up backrow card's compact `CardFace`: the
// art across the face with the name in a band below it (`boardLookOf`). R3340000: it carries the look's animated and
// signed flags, so the board face and the full face read one decision, and its art moves while it holds a motion slot.
// R3343001: a Default level draws the card's default look (versions.ts `lookOn`): a Mythic's Full art while the setting
// is on (so `wearsFullArt`), a Legendary's Extended art whatever it is.
// R9235000: a board face wears every other worn level too, full art or not (`wornBoardLook`), and with "Default looks on
// the board" on (`useCardLook`'s `plain`) the card's Default look alone.

import { createContext, createElement, useContext, type ReactElement, type ReactNode } from "react";

import { ECONOMY_LIVE } from "@jackioh/server-config";

import { COSMETICS, COSMETIC_LEVELS } from "../wire/generated/cosmetics.ts";
import { artLayers } from "./art/manifest.ts";
import { FULL_ART_MOTION, artMotionFor, type ArtMotion } from "./art/motion.ts";
import {
  ANIMATED_ART_ID_PREFIX,
  OwnershipContext,
  TheirCopyContext,
  ownsCosmetic,
  useCardPicks,
  type CardOwnership,
  type CardPicks,
  type Cosmetic,
  type OwnedByCard,
} from "./cosmetics.ts";
import fullArtTokens from "./fullArtTokens.json";
import { frameRarity } from "./frame.ts";
import type { FaceModel } from "./model.ts";
import { CARD_SETTINGS_DEFAULTS, readCardSettings, useCardSettings, type BoardNamesOption } from "./settings.ts";
import { isGlitch } from "./glitch.ts";
import { pickIdOf } from "./lookOf.ts";
import { getStored } from "../net/storage.ts";
import {
  DEFAULT_VARIANT,
  NORMAL_LOOK,
  VERSION_ANIMATED_ID,
  VERSION_FULL_ART_ID,
  defaultLookOf,
  isFullBleed,
  levelOf,
  levelOfPick,
  lookOn,
  offeredOn,
  wornLevel,
  type CardLook,
} from "./versions.ts";

/**
 * R2655000: a full art's tier, the cosmetics' own rarity scale's: the still Epic, the animated
 * Legendary, the signed Mythic; R2715000: and the Animated art, an Epic that prints the normal face.
 */
export type FullArtTier = "Epic" | "Legendary" | "Mythic" | "Animated";

/** R2655000, R2715000: the tiers, as the registry lists each card's full arts (the Animated art appended last). */
export const FULL_ART_TIERS: readonly FullArtTier[] = ["Epic", "Legendary", "Mythic", "Animated"];

/** R2655000: the tiers that print full art, the face's whole layout. */
export const FULL_ART_LAYOUT_TIERS: readonly FullArtTier[] = ["Epic", "Legendary", "Mythic"];

/**
 * R2655000, R2715000: the tier a registry entry is: "Animated" for an Epic `animated-` full art, its
 * rarity for any other full art of a layout tier, and null for anything else.
 */
export function fullArtTierOfEntry(cosmetic: Cosmetic): FullArtTier | null {
  if (cosmetic.kind !== "fullArt") return null;
  if (cosmetic.id.startsWith(ANIMATED_ART_ID_PREFIX)) return cosmetic.rarity === "Epic" ? "Animated" : null;
  return (FULL_ART_LAYOUT_TIERS as readonly string[]).includes(cosmetic.rarity) ? (cosmetic.rarity as FullArtTier) : null;
}

/** R2655000: each full-art card's full arts, by tier, from the registry's `fullArt` entries. */
export const FULL_ARTS_OF_CARD: ReadonlyMap<string, ReadonlyMap<FullArtTier, string>> = (() => {
  const out = new Map<string, Map<FullArtTier, string>>();
  for (const cosmetic of COSMETICS) {
    const tier = fullArtTierOfEntry(cosmetic);
    if (tier === null || cosmetic.kind !== "fullArt") continue;
    const tiers = out.get(cosmetic.card) ?? new Map<FullArtTier, string>();
    tiers.set(tier, cosmetic.id);
    out.set(cosmetic.card, tiers);
  }
  return out;
})();

/** R2655001: the cards that print full art, by card id: every card the registry has a full art of. */
export const FULL_ART_CARDS: ReadonlySet<string> = new Set(FULL_ARTS_OF_CARD.keys());

/** Each full-art card, to the id of its Epic full art, what a pick of `true` names (R2655000). */
export const FULL_ART_OF_CARD: ReadonlyMap<string, string> = new Map(
  [...FULL_ARTS_OF_CARD].flatMap(([card, tiers]): [string, string][] => {
    const epic = tiers.get("Epic");
    return epic === undefined ? [] : [[card, epic]];
  }),
);

/** R2655002: each token that prints its parent card's full art, to that parent (`fullArtTokens.json`). */
export const FULL_ART_TOKEN_PARENT: ReadonlyMap<string, string> = new Map(
  Object.entries(fullArtTokens as Readonly<Record<string, readonly string[]>>).flatMap(([parent, tokens]) =>
    tokens.map((token): [string, string] => [token, parent]),
  ),
);

/** R2655002: the card whose full art `defId` prints: a listed token's parent, else the card itself. */
export function fullArtSource(defId: string): string {
  return FULL_ART_TOKEN_PARENT.get(defId) ?? defId;
}

/**
 * R2715001: the moving art `defId` draws (motion.ts): its full-art card's, a listed token's parent's, or (R2725000) a
 * borrowed one on a card offered an animated level (R3015000: the Default's, `artMotionFor`); R8876000: or on one whose
 * picture is delivered in layers, which have no loops of their own; none otherwise.
 */
export function artMotionOf(defId: string): ArtMotion | null {
  const source = fullArtSource(defId);
  return FULL_ART_MOTION[source] ?? (offeredOn(VERSION_ANIMATED_ID, source) || artLayers(defId, false) !== null ? artMotionFor(source) : null);
}

/**
 * Whether `defId` has a full-art face (R2655001): a registry full art or a listed token's (R2655002), never
 * the Glitch. A Training Grounds Legacy card has its own id (R2511000), so the Core card's art is never its.
 * R2725000: these are the cards the Full-art cards setting prints full art on with no pick of their own.
 */
export function isFullArtCard(defId: string): boolean {
  return !isGlitch(defId) && FULL_ART_CARDS.has(fullArtSource(defId));
}

/** R3015002: the levels that add the full-art frame: Full art's first, Alt art's and the Sketch's second. */
const FULL_ART_LEVELS: readonly string[] = Object.entries(COSMETIC_LEVELS)
  .filter(([, level]) => level.adds === "fullArt")
  .map(([id]) => id);

/**
 * R2725000: whether a copy of `defId` may wear full art at all: a full-art card, or one offered a level that adds the
 * full-art frame (R2940001: Alt full art; R3015002: the Sketch's full art), every level above it wearing it too;
 * R3343001: or one whose default look is full bleed (a Mythic's Full art); never the Glitch. R9962000: a Battlegrounds
 * rewrite may where its original does.
 */
export function wearsFullArt(defId: string): boolean {
  const source = fullArtSource(pickIdOf(defId));
  return (
    isFullArtCard(source) ||
    (!isGlitch(defId) && (isFullBleed(defaultLookOf(source)) || FULL_ART_LEVELS.some((id) => offeredOn(id, source))))
  );
}

/**
 * R2655000: the id of the full art of `defId` (a full-art card, not a token) that `pick` names: its Epic for
 * `true`, one of its own ids for that id; null otherwise.
 */
export function fullArtIdOf(defId: string, pick: boolean | string | null | undefined): string | null {
  const tiers = FULL_ARTS_OF_CARD.get(defId);
  if (tiers === undefined) return null;
  if (pick === true) return tiers.get("Epic") ?? null;
  if (typeof pick !== "string") return null;
  return [...tiers.values()].includes(pick) ? pick : null;
}

/** R2655000: the pick that wears the full art `id` on `defId`: `true` for its Epic, as the store has always held it, and the id for a Legendary, a Mythic or (R2715000) an Animated art. */
export function fullArtPickOf(defId: string, id: string): boolean | string {
  return FULL_ART_OF_CARD.get(defId) === id ? true : id;
}

/**
 * Whether `face`'s full layout prints full art: with no `fullArtOn`, a full-art card's (`isFullArtCard`) while the
 * Full-art cards setting is on; R2725000: given the caller's `useFullArt(defId)`, any card that may wear it
 * (`wearsFullArt`). R3046000: a compact face and a board minion do too, as a full face does, with the name below the
 * art (CardFace, MinionFace).
 */
export function showsFullArt(face: FaceModel, fullArtOn?: boolean): boolean {
  return fullArtOn === undefined ? readCardSettings().fullArt && isFullArtCard(face.defId) : fullArtOn && wearsFullArt(face.defId);
}

const FullArtAllowedContext = createContext(true);

/** R1108000: the faces below it print full art only when `allowed` (practice.tsx: not in a lesson). */
export function FullArtAllowed({ allowed, children }: { allowed: boolean; children?: ReactNode }): ReactElement {
  return createElement(FullArtAllowedContext.Provider, { value: allowed }, children);
}

const FullFacesFramedContext = createContext(false);

/**
 * R9962002: below it a full face keeps its frame, its words and its tribes whatever version it wears, for a mode whose
 * cards are read off them (BattlegroundsScreen.tsx). A compact face or a board minion, which prints no words, still
 * fills with its art.
 */
export function FullFacesFramed({ children }: { children?: ReactNode }): ReactElement {
  return createElement(FullFacesFramedContext.Provider, { value: true }, children);
}

/** R9962002: whether a `FullFacesFramed` is above. */
export function useFullFacesFramed(): boolean {
  return useContext(FullFacesFramedContext);
}

/**
 * R1313000: what the faces below a `FullArtOwned` own: `"every"`, or the cosmetics the viewer owns
 * by card. R1655000: not the full arts alone, every per-card cosmetic.
 */
export type FullArtOwnership = CardOwnership;

/** R1313000: no cosmetic owned past the defaults and starters: an account's while its ownership is unread, or a pending one's. */
export const NO_FULL_ART: OwnedByCard = new Map();

/** R1310004: the localStorage key whose "1", set before the page loads, gates full art in a development build (e2e spec 45). */
export const E2E_FULL_ART_GATED_KEY = "jackioh.e2e.fullArtGated";

/**
 * R1313000: whether ownership decides full art: once the economy is `live`, in a production build; dev, e2e
 * and tests count every full art as owned. R1310004: unless a development build's e2e run asks (`e2eGated`).
 */
export function fullArtGated(live: boolean, mode: string, e2eGated: boolean = false): boolean {
  return live && (mode === "production" || (mode === "development" && e2eGated));
}

function e2eAsksFullArtGate(): boolean {
  if (import.meta.env.MODE !== "development") return false;
  // A private window or blocked site data: no e2e run asked.
  return getStored(E2E_FULL_ART_GATED_KEY) === "1";
}

/** R1313000: this build's `fullArtGated`. */
export const FULL_ART_GATED: boolean = fullArtGated(ECONOMY_LIVE, import.meta.env.MODE, e2eAsksFullArtGate());

/** R1313000, R1655000: the faces below it own only what `owned` holds; `"every"` with none above it. */
export function FullArtOwned({ owned, children }: { owned: FullArtOwnership; children?: ReactNode }): ReactElement {
  return createElement(OwnershipContext.Provider, { value: owned }, children);
}

const OwnCopyContext = createContext(false);

/** R1313000: the faces below it are the viewer's own copies when `own`, or when an `OwnCopy` above it says so. */
export function OwnCopy({ own, children }: { own: boolean; children?: ReactNode }): ReactElement {
  const outer = useContext(OwnCopyContext);
  return createElement(OwnCopyContext.Provider, { value: own || outer }, children);
}

/** R1655000: whether the face drawn here is the viewer's own copy: what the inspect overlays and the detail view pass a `CardFace` as `worn`. */
export function useOwnCopy(): boolean {
  return useContext(OwnCopyContext);
}

/** R1834000: a full-art pick (R2725000: and augments) shown on a card's own copies below it in place of the store's. */
const FullArtShownContext = createContext<{ defId: string; pick: boolean | string | undefined; augments: readonly string[] | undefined } | null>(null);

/**
 * R1834000: the viewer's own copies of `defId` below it print as if its full-art pick were `pick`, without
 * the store holding it: the Collection's preview, which must write no pick (cards/cardPicksSync.ts sends each).
 * R2725000: and as if its older augments were `augments`, none when not given: the store's never layer on a shown pick
 * (the Stats drill-down gives the setting's pick alone, R3011000); with no `pick`, the setting decides the level,
 * as with no pick of the card's own. R3015005: the Collection shows a level by its id, with no augments.
 */
export function FullArtShown({
  defId,
  pick,
  augments,
  children,
}: {
  defId: string;
  pick?: boolean | string;
  augments?: readonly string[];
  children?: ReactNode;
}): ReactElement {
  return createElement(FullArtShownContext.Provider, { value: { defId, pick, augments } }, children);
}

/**
 * R2725000, R3015005: what a copy of `defId` wears: one level's look (`lookOfLevel`). NORMAL_LOOK below a
 * `FullArtAllowed` of false (R1108000) and on the Glitch. Below a `TheirCopy` and not the viewer's own, its owner's
 * loadout entry's level (R1834004; a loadout frozen before #3015 read by `levelOfPick`) where the card is offered it,
 * which the server holds to ownership (R1834001), while the Full-art cards setting is on. The viewer's own copy (`worn`,
 * or below an `OwnCopy`): the level its pick names (a `FullArtShown`'s, else the store's; with none, `true` while the
 * setting is on, a full-art card's Full art), worn where offered and owned (R1313000, R2725001), else the highest below
 * it that is (`wornLevel`), as the server freezes it (R1834002). Any other copy wears the setting's, where every
 * cosmetic counts as owned. R1310004: with no ownership above it every level counts as owned on the cards it is
 * offered. R2655002: a listed token reads its parent's (`fullArtSource`). R3343001: a Default level draws the card's
 * default look (`lookOn`), a full-bleed one only while the setting is on, every copy alike. R9235000: with `plain`, every
 * copy wears the card's Default look alone, whatever its pick or its owner's loadout says.
 */
export function useCardLook(defId: string, worn: boolean = false, plain: boolean = false): CardLook {
  const { fullArt } = useCardSettings();
  const allowed = useContext(FullArtAllowedContext);
  const owned = useContext(OwnershipContext);
  const ownCopy = useContext(OwnCopyContext);
  const theirs = useContext(TheirCopyContext);
  const shown = useContext(FullArtShownContext);
  const source = fullArtSource(defId);
  const stored = useCardPicks(source);
  if (!allowed || isGlitch(defId)) return NORMAL_LOOK;
  if (plain) return lookOn(source, null, fullArt);
  const own = worn || ownCopy;
  if (!own && theirs !== null) {
    // R9962000: a Battlegrounds rewrite wears its original's.
    const original = fullArtSource(pickIdOf(defId));
    if (!fullArt) return lookOn(original, null, false);
    const entry = theirs.cards[original];
    return lookOn(original, wornLevel(levelOfPick(original, entry?.fullArt, entry?.augments), (id) => offeredOn(id, original)), fullArt);
  }
  if (own) return ownCopyLook(source, shown?.defId === source ? { fullArt: shown.pick, augments: shown.augments } : stored, owned, fullArt);
  return lookOn(source, wornLevel(levelOfPick(source, fullArt, []), (id) => offeredOn(id, source) && owned === "every"), fullArt);
}

/**
 * R2725000, R3015005: what the viewer's own copy of `source` (`fullArtSource`) wears given its `picks`, the
 * cosmetics it `owned` and the Full-art cards setting `fullArtOn`: what `useCardLook` answers for one, and
 * what the homescreen's deal asks before a face is drawn (R9366000).
 */
export function ownCopyLook(
  source: string,
  picks: Pick<CardPicks, "fullArt" | "augments">,
  owned: CardOwnership,
  fullArtOn: boolean,
): CardLook {
  const wears = (id: string): boolean => offeredOn(id, source) && ownsCosmetic(owned, source, id);
  return lookOn(source, wornLevel(levelOfPick(source, picks.fullArt ?? fullArtOn, picks.augments ?? []), wears), fullArtOn);
}

/**
 * R2725002: the tier a look printed as before #2725, the face's `data-full-art-tier`: the Full art version the Epic,
 * with Animated the Legendary and with both augments the Mythic; the normal face with Animated the Animated art; null
 * for the normal face otherwise. R3343001: a Default level drawing a default look reads as that look: a Mythic's Full
 * art as Full art's, a Legendary's Extended art, moving, as the Animated art.
 */
export function tierOfLook(look: CardLook): FullArtTier | null {
  if (look.version === VERSION_FULL_ART_ID) return look.animated ? (look.signed ? "Mythic" : "Legendary") : "Epic";
  const defaultLevel = look.level === null || levelOf(look.level)?.variant === DEFAULT_VARIANT;
  return defaultLevel && look.animated ? "Animated" : null;
}

/**
 * R3046000: the look a board face wears (a Unit's `MinionFace`, a face-up backrow card's compact `CardFace`) given the
 * `look` its full face would (`useCardLook`): where the full face prints full art (`showsFullArt`, any full-art level,
 * R3015002), that level's art, laid across the face with its name in a band below it. R3340000: it carries the level's
 * `animated` and `signed` flags, which the board face reads as the full face does to move its art while a slot is its (a
 * board face draws no signature, sweep or drift: R2715000's tiers' marks stay the full face's). Null where the full face
 * prints none, so a board face that is not full art keeps its window.
 */
export function boardLookOf(face: FaceModel, look: CardLook): CardLook | null {
  if (!showsFullArt(face, isFullBleed(look.version))) return null;
  return { level: look.version, version: look.version, animated: look.animated, signed: look.signed };
}

/**
 * R9235000: the look a card in play on the board draws, given the `look` its full face would (`useCardLook`): its
 * full-art look (`boardLookOf`), else the look itself where it wears a level of a variant other than the Default, else
 * the normal face. A Default level names no version there, so a card wearing no look draws as it did, a Legendary's
 * Extended art default among them.
 */
export function wornBoardLook(face: FaceModel, look: CardLook): CardLook {
  const bleed = boardLookOf(face, look);
  if (bleed !== null) return bleed;
  const level = look.level === null ? null : levelOf(look.level);
  return level === null || level.variant === DEFAULT_VARIANT ? NORMAL_LOOK : look;
}

/**
 * R3339000: whether `versionId` is a full-art-shaped level:
 * Full art, Alt full art (rank >= 2), Sketch full art (rank >= 2), Extended art,
 * Out of frame, Immersive, Prismatic, Set showcase, or any animated or signed level of them.
 */
export function isFullArtShapedVersion(versionId: string | null | undefined): boolean {
  if (versionId === null || versionId === undefined) return false;
  const level = levelOf(versionId);
  if (level === null) return false;
  const { variant, rank } = level;
  if (
    variant === "full-art" ||
    variant === "extended-art" ||
    variant === "out-of-frame" ||
    variant === "immersive" ||
    variant === "prismatic" ||
    variant === "set-showcase"
  ) {
    return true;
  }
  if ((variant === "alt-art" || variant === "sketch") && rank >= 2) {
    return true;
  }
  return false;
}

/**
 * R3339000: whether a card in play on the board is art-first:
 * - it wears a full-art-shaped level (`look`, the look its full face would wear); or
 * - it is Legendary or Mythic, in any look.
 */
export function isArtFirstBoardFace(face: Pick<FaceModel, "rarity" | "printedRarity">, look: CardLook): boolean {
  const rarity = frameRarity(face);
  if (rarity === "Legendary" || rarity === "Mythic") return true;
  return isFullArtShapedVersion(look.version);
}

/**
 * R3339000: whether a board card displays its name plate statically:
 * - "always": all cards show their static name plate.
 * - "never": no cards show their static name plate (shown on hover or focus).
 * - "artFirst" (default): art-first cards hide their static name plate (shown on hover or focus);
 *   normal Common to Epic cards keep their name plate.
 */
export function showsStaticBoardName(
  artFirst: boolean,
  setting: BoardNamesOption = CARD_SETTINGS_DEFAULTS.boardNames,
): boolean {
  if (setting === "always") return true;
  if (setting === "never") return false;
  return !artFirst;
}

/**
 * R3339000: how a card in play on the board draws its name: `staticName`, a name plate that is always there, or else a
 * hover plate; and `artFirst`, whether it is drawn art first (edge to edge, no static name, no type line). A card is
 * drawn art first only where its name is hidden: under "Always" an art-first card keeps R3046000's band (a Unit its
 * oval, if its look is no full art), the name beside the art it was promised with.
 */
export function boardNameOf(
  face: Pick<FaceModel, "rarity" | "printedRarity">,
  look: CardLook,
  setting: BoardNamesOption,
): { artFirst: boolean; staticName: boolean } {
  const classified = isArtFirstBoardFace(face, look);
  const staticName = showsStaticBoardName(classified, setting);
  return { artFirst: classified && !staticName, staticName };
}

/**
 * Whether a copy of `defId` prints full art on its full face (R2725000: it wears the Full art version, R2940001: or Alt full art;
 * R3015002: any full-art level or one above it; R9962002: none does below a `FullFacesFramed`), not the Animated art's normal face (R2715000).
 */
export function useFullArt(defId: string, worn: boolean = false): boolean {
  const framed = useFullFacesFramed();
  return isFullBleed(useCardLook(defId, worn).version) && !framed;
}
