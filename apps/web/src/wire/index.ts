// `@jackioh/shared` for the web client (docs/v0.3.0/SURFACE.md §10.4): the wire types and the small
// helpers every client layer imports. apps/web/aliases.ts and tsconfig.json
// alias the specifier here, so the files that import it need no edit.
//
// THE TYPES ARE GENERATED. `cargo test -p jackioh-engine --features ts export_bindings` writes one
// file per Rust wire type into `./generated/` (ts-rs, SURFACE §5.1), so the client is typed against
// exactly the JSON the Rust engine and server produce; CI regenerates them and fails on a diff. Two
// names are not generated, because Rust spells them as aliases or as more than one type, and are
// kept here by hand: `CardDefs` (a type alias in Rust) and `BackrowView` (Rust's is the face-up or
// face-down zone; the client's also admits `null`, an empty zone, as TypeScript's always did).
//
// THE HELPERS ARE HAND-KEPT. The runtime values the client imports (`keywordKey`, `fillParams`,
// `readCodeInput`, `emoteGate`, `parseAim`, …) are the TypeScript sources the server's Rust port
// was made from, kept here as the client's own (`./catalog.ts`, `./codes.ts`, `./emotes.ts`,
// `./aim.ts`). The server's copies are `crates/engine/src/wire/*.rs`;
// both read `crates/engine/tests/fixtures/code-input-cases.json` (`./codes.test.ts`), so the reading
// of a typed code cannot drift between them.

import type { BackrowView as BackrowSlot } from "./generated/BackrowView.ts";
import type { CardDef } from "./generated/CardDef.ts";
import type { GameEventType } from "./generated/GameEventType.ts";
import type { KeywordKind } from "./generated/KeywordKind.ts";
import { KEYWORD_KINDS as PRINTED_KINDS, UNPRINTED_KEYWORD_KINDS as UNPRINTED_KINDS } from "./catalog.ts";

// ---------------------------------------------------------------------------------------------
// generated: catalog-types, actions, events, view
// ---------------------------------------------------------------------------------------------

export type { Action } from "./generated/Action.ts";
export type { ActionBody } from "./generated/ActionBody.ts";
export type { ActivationSource } from "./generated/ActivationSource.ts";
export type { ActivationView } from "./generated/ActivationView.ts";
export type { AttacksView } from "./generated/AttacksView.ts";
export type { AttackForecast } from "./generated/AttackForecast.ts";
export type { BoardPlace } from "./generated/BoardPlace.ts";
export type { BoughtCard } from "./generated/BoughtCard.ts";
export type { CardCost } from "./generated/CardCost.ts";
export type { CardDef } from "./generated/CardDef.ts";
export type { CardFace } from "./generated/CardFace.ts";
export type { CardMark } from "./generated/CardMark.ts";
export type { CardType } from "./generated/CardType.ts";
export type { CardView } from "./generated/CardView.ts";
export type { CombatForecast } from "./generated/CombatForecast.ts";
export type { CraftEffect } from "./generated/CraftEffect.ts";
export type { CraftFieldOption } from "./generated/CraftFieldOption.ts";
export type { CraftFrame } from "./generated/CraftFrame.ts";
export type { CraftHat } from "./generated/CraftHat.ts";
export type { CraftHatKind } from "./generated/CraftHatKind.ts";
export type { CraftItemKind } from "./generated/CraftItemKind.ts";
export type { CraftKeyword } from "./generated/CraftKeyword.ts";
export type { CraftMode } from "./generated/CraftMode.ts";
export type { CraftOffer } from "./generated/CraftOffer.ts";
export type { CraftRecipe } from "./generated/CraftRecipe.ts";
export type { CraftVerb } from "./generated/CraftVerb.ts";
export type { CreditView } from "./generated/CreditView.ts";
export type { Enchantment } from "./generated/Enchantment.ts";
export type { Flavor } from "./generated/Flavor.ts";
export type { GameEvent } from "./generated/GameEvent.ts";
export type { GameEventType } from "./generated/GameEventType.ts";
export type { GameOverReason } from "./generated/GameOverReason.ts";
export type { HeroPowerView } from "./generated/HeroPowerView.ts";
export type { JlardsDeckCard } from "./generated/JlardsDeckCard.ts";
export type { JlardsSetup } from "./generated/JlardsSetup.ts";
export type { JlardsSideView } from "./generated/JlardsSideView.ts";
export type { JlardsView } from "./generated/JlardsView.ts";
export type { Keyword } from "./generated/Keyword.ts";
export type { KeywordKind } from "./generated/KeywordKind.ts";
export type { LibraryOverflowOutcome } from "./generated/LibraryOverflowOutcome.ts";
export type { LibraryView } from "./generated/LibraryView.ts";
export type { MarketOfferView } from "./generated/MarketOfferView.ts";
export type { MarketSaleView } from "./generated/MarketSaleView.ts";
export type { MarketplaceView } from "./generated/MarketplaceView.ts";
export type { ModePreview } from "./generated/ModePreview.ts";
export type { ModifierView } from "./generated/ModifierView.ts";
export type { MulliganView } from "./generated/MulliganView.ts";
export type { NextBuy } from "./generated/NextBuy.ts";
export type { Param } from "./generated/Param.ts";
export type { PendingOption } from "./generated/PendingOption.ts";
export type { PendingPromptView } from "./generated/PendingPromptView.ts";
export type { PendingView } from "./generated/PendingView.ts";
export type { PileKind } from "./generated/PileKind.ts";
export type { PileView } from "./generated/PileView.ts";
export type { PlayerId } from "./generated/PlayerId.ts";
export type { PlayerView } from "./generated/PlayerView.ts";
export type { PredictOutcome } from "./generated/PredictOutcome.ts";
export type { PreviewValue } from "./generated/PreviewValue.ts";
export type { PrintedRarity } from "./generated/PrintedRarity.ts";
export type { PromptKind } from "./generated/PromptKind.ts";
export type { QuestView } from "./generated/QuestView.ts";
export type { Rarity } from "./generated/Rarity.ts";
export type { RevealAt } from "./generated/RevealAt.ts";
export type { RevealedHandCard } from "./generated/RevealedHandCard.ts";
export type { Row } from "./generated/Row.ts";
export type { SandboxOp } from "./generated/SandboxOp.ts";
export type { SecretChoice } from "./generated/SecretChoice.ts";
export type { Selection } from "./generated/Selection.ts";
export type { SetName } from "./generated/SetName.ts";
export type { SideView } from "./generated/SideView.ts";
export type { SpawnZone } from "./generated/SpawnZone.ts";
export type { SplashHit } from "./generated/SplashHit.ts";
export type { StarscapeNodeView } from "./generated/StarscapeNodeView.ts";
export type { StarscapeReward } from "./generated/StarscapeReward.ts";
export type { StarscapeView } from "./generated/StarscapeView.ts";
export type { Tag } from "./generated/Tag.ts";
export type { TallyView } from "./generated/TallyView.ts";
export type { WoozyBlur } from "./generated/WoozyBlur.ts";
export type { TrampleOverflow } from "./generated/TrampleOverflow.ts";
export type { Tuning } from "./generated/Tuning.ts";
export type { UnitView } from "./generated/UnitView.ts";
export type { ViewPatch } from "./generated/ViewPatch.ts";
export type { ViewStep } from "./generated/ViewStep.ts";
export type { Zone } from "./generated/Zone.ts";
export type { ZoneChoice } from "./generated/ZoneChoice.ts";
export type { ZoneRef } from "./generated/ZoneRef.ts";

// ---------------------------------------------------------------------------------------------
// by hand: the names Rust does not generate
// ---------------------------------------------------------------------------------------------

/** Every card definition by catalog id (Rust's `CardDefs`, an alias ts-rs does not export). */
export type CardDefs = Record<string, CardDef>;

/** One backrow zone as a view draws it: its card face up or face down, or `null` when it is empty. */
export type BackrowView = BackrowSlot | null;

/** `Omit` over each member of a union, so a discriminated union keeps its discriminant. */
export type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;

/**
 * Every event type, for the animation and sound tables' tests (BUILD M5-T4), in the engine's order
 * (`GameEventType::ALL`).
 *
 * `satisfies readonly GameEventType[]` below is only a SUBSET check — it rejects a member that is
 * not a `GameEventType` and says nothing about one that is missing. `GameEventTypesAreExhaustive`
 * underneath the array closes that direction, so a new event in the Rust union fails `tsc` here.
 */
export const GAME_EVENT_TYPES = [
  "cardPlayed",
  "cardResolved",
  "summoned",
  "damage",
  "healthLost",
  "healed",
  "divineShieldLost",
  "destroyed",
  "enteredGraveyard",
  "exiled",
  "bounced",
  "burned",
  "fatigue",
  "libraryOverflow",
  "discarded",
  "drawn",
  "addedToHand",
  "shuffledIn",
  "buffed",
  "keywordGranted",
  "counterChanged",
  "costChanged",
  "modifierChanged",
  "radiantSet",
  "transformed",
  "fused",
  "positionSwitched",
  "controlChanged",
  "rotated",
  "swapped",
  "locked",
  "trapFired",
  "attackDeclared",
  "attackCancelled",
  "manaChanged",
  "turnStarted",
  "turnEnded",
  "turnAutoEnded",
  "promptOpened",
  "promptAnswered",
  "drawOffered",
  "drawAnswered",
  "emoted",
  "gameOver",
  "cardAnnounced",
  "countered",
  "stolen",
  "unlocked",
  "activated",
  "animated",
  "deanimated",
  "crumbled",
  "degraded",
  "upgraded",
  "numberChanged",
  "redirected",
  "healthSet",
  "questProgressed",
  "questCompleted",
  "rolledBack",
  "chaosRolled",
  "flickered",
  "drawLimited",
  "turnCutShort",
  "marked",
  "glitched",
  "fengShui",
  "translated",
  "discardPrevented",
  "deradianted",
  "manaSpent",
  "damageAbsorbed",
  // Issue #5045: a damage pool nullified part of a hit (R5045000).
  "damageNullified",
  // Issue #3857: a hero kept Armor (R3857000).
  "armorGained",
  // Issue #5183: a hit wore a hero's Armor down by 1 (R5183000).
  "armorWorn",
  // Issue #3925: a resolution loop reached the loop cap (R3925000).
  "loopCapped",
  "jadeChanged",
  "secretChosen",
  "secretRevealed",
  "predicted",
  // #831's patch (C+ #62 KY's Papaya, R831003).
  "curveDrawn",
  // Stinkyscape+ E7 (S+ #109 Lancer, #126 Vela, #127 Corvus, R3554005).
  "lineDrawn",
  // Meditative+ #18 Cognitive Offloading's autopilot (R1183002).
  "autopilotEngaged",
  // Stinkyscape's Dormant: a Dormant card awakened (issue #1839, R1839002).
  "awakened",
  // Stinkyscape+ Evolve: a card evolved (issue #3536, R3536005).
  "evolved",
  // Issue #1838's Trade (R1838001).
  "traded",
  // #7760's Disenchant: a hand card put into its owner's graveyard by its Disenchant (R7760020).
  "disenchanted",
  // Issue #1840's Credits (R1840005); its Resources are hand cards since #2250 (R2250000).
  "marketCreditsChanged",
  // Issue #1853's Marketplace: a card bought, a card sold from the hand (R1853003, R1861000).
  "marketBought",
  "marketSold",
  // Stinkyscape's Starship: a piece fused into its owner's Dormant Starship, and a Starship launched
  // (issue #1852, R1852000, R1852003).
  "starshipFused",
  "starshipLaunched",
  // Issue #1843's two endings: a vote, the agreement that removes a player, the escape (R1843000, R1843002).
  "voteCast",
  "votedOut",
  "fled",
  // Stinkyscape #148 Alteran Reach's starscape map (#1847, R1847001).
  "starscapeTravelled",
  // #1850's card-on-card verbs: a permanent held beneath a card (R1850003).
  "held",
  // Issue #1855's Anomalies: a side's board replaced by a preset (R1855000).
  "boardReplaced",
  // Issue #2652: a card's coin flips or die rolls, one batch per verb or hook (R2652001).
  "rolled",
  // Issue #2783: a card's hook begins to resolve, a marker for the cues of #2782 (R2783000).
  "hookResolving",
  // #5865's Heroic option keys and Unlucky outcomes, markers (R5865403, R5865402).
  "heroicOption",
  "unlucky",
  // R8389003: the option a card took, chosen or rolled, shown to both seats.
  "optionTaken",
  // R7781009: a crit roll settled, a marker.
  "critRolled",
  // R8856000: a card's own chance, for the game record alone.
  "outcomeRolled",
  // R5865990: a pile moved lane.
  "unitMoved",
  // Jlore Jlards (§19): the shop, Valor, Prophet, Buys, and the hand and deck that go round.
  "bought",
  "pileTaken",
  "valorChanged",
  "prophetChanged",
  "buysChanged",
  "gloryReached",
  "pileLocked",
  "libraryRecycled",
  "handCleared",
  // R7769005: a resource other than mana gained, a watcher's cue.
  "resourceGained",
] as const satisfies readonly GameEventType[];

/**
 * The other half of the check: a `GameEventType` missing from `GAME_EVENT_TYPES` is a COMPILE ERROR
 * naming it — `Type '"newThing"' does not satisfy the constraint 'never'`. A type alias, so it costs
 * no runtime bytes.
 */
type NoneMissing<T extends never> = T;

export type GameEventTypesAreExhaustive = NoneMissing<Exclude<GameEventType, (typeof GAME_EVENT_TYPES)[number]>>;

/** The same guard for the keyword lists: a `KeywordKind` in neither `KEYWORD_KINDS` nor `UNPRINTED_KEYWORD_KINDS` is a compile error. */
export type KeywordKindsAreExhaustive = NoneMissing<
  Exclude<KeywordKind, (typeof PRINTED_KINDS)[number] | (typeof UNPRINTED_KINDS)[number]>
>;

// ---------------------------------------------------------------------------------------------
// hand-kept helpers
// ---------------------------------------------------------------------------------------------

// The catalog vocabulary's runtime half. Its types are the generated ones above; `./catalog.ts`
// declares its own copies only for its functions' signatures, which are the same shapes, but for
// `SetName`, which it takes from the generated file, and `SHIPPED_SETS`, which it takes from
// `./engineConfig.ts` (both read from the engine's set table, R3114000).
export {
  KEYWORD_KINDS,
  LEAN_NEWEST,
  PARAM_PLACEHOLDER,
  SHIPPED_SETS,
  UNPRINTED_KEYWORD_KINDS,
  fillParams,
  hasKeyword,
  isLeanPick,
  keywordKey,
  leanPicks,
  leanSetOf,
  newestShippedSet,
  opponentOf,
  paramPlaceholders,
  setShips,
} from "./catalog.ts";
export type { LeanPick } from "./catalog.ts";

export * from "./formats.ts";
export * from "./codes.ts";
export * from "./emotes.ts";
export * from "./aim.ts";
