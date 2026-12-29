// R2784000: what the /dev/fx gallery (routes/dev/fx.tsx) plays: a fixture event for every motif on a
// view's own ids, the entry it fills, and a card's table entry as a play that resolves (#2793, #2796:
// a motif, a card recipe, a set piece or a Field card's aura on the board; R2797000 a death, trigger
// or activate motif too, from its hook's marker). Pure, so the motif tests plan from the same fixtures
// the gallery shows. R2794000: it also plays a marquee Unit's entrance as the Unit lands, and Classic's
// Flourishes on their own fixtures. R3332000: an entry's `entrance` plays as its card lands, whatever the
// entry's kind, a Field Spell's face up in the backrow; R3332001 over the board its entrance reads
// (`galleryBoardOf`: Felinor Fiender's over three Felinors; R3334004 Starfleet Commander's over a
// Dormant Starship).

import { opponentOf } from "@jackioh/shared";
import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";

import { DORMANT_STARSHIP_ID } from "../../cards/fused.ts";
import { ANOMALY_FOUND_ID } from "../../cards/anomalies.ts";
import { DUO_MARK, DUO_MARK_COLOR } from "../../cards/marks.ts";
import { animationRow, scaleForSpeed, SET_PIECE_HOLD_MS, type AnimationEntry, type SetPieceClaimer } from "../../game/animations.ts";
import { FROZEN_MARK, FROZEN_MARK_COLOR } from "../../stats/config.ts";
import { CATALOG } from "../../wire/cards.ts";
import { isAuraFieldType } from "../aura/looks.ts";
import { entranceKeyOf } from "../cardFx.ts";
import type { CardRecipeKey } from "../cards/bespoke.ts";
import { graveRiseFixture } from "../cards/classic/backFromTheGy.ts";
import { glitchOutFixture } from "../cards/classic/glitch.ts";
import { pageMendFixture } from "../cards/classic/bookOfHeal.ts";
import { taxSeizureFixture } from "../cards/classic/incomeTax.ts";
import { sceptreLocketFixture } from "../cards/classic/infiniScepter.ts";
import { shrineDescentFixture } from "../cards/classic/inTooDeep.ts";
import { webRedirectFixture } from "../cards/classic/joro.ts";
import { crownSwapFixture } from "../cards/classic/kingWagtoggle.ts";
import { titanLeafFixture } from "../cards/classic/natureTitan.ts";
import { palantirGazeFixture } from "../cards/classic/palantir.ts";
import { recycleLoopFixture } from "../cards/classic/recycle.ts";
import { secondGustFixture } from "../cards/classic/secondWind.ts";
import { tyrantCommandFixture } from "../cards/classic/spellTyrant.ts";
import { felinorBoard } from "../cards/core/felinorFiender.ts";
import { holoLoomFixture } from "../cards/classicplus/aiSlop.ts";
import { killNotchFixture } from "../cards/classicplus/botLoser.ts";
import { chaosLeverFixture } from "../cards/classicplus/callToChaos.ts";
import { printSlotFixture } from "../cards/classicplus/datacenter.ts";
import { batterBubbleFixture } from "../cards/classicplus/deathBoil.ts";
import { pancakeMouthFixture } from "../cards/classicplus/devour.ts";
import { bannerFoldFixture } from "../cards/classicplus/flagbearer.ts";
import { doughArmFixture } from "../cards/classicplus/fluffyGrip.ts";
import { spatulaFlipFixture } from "../cards/classicplus/frostspatula.ts";
import { whiteoutFixture } from "../cards/classicplus/frozenWastes.ts";
import { grapeBounceFixture } from "../cards/classicplus/goldenGrape.ts";
import { packLobFixture } from "../cards/classicplus/jlease.ts";
import { relicSpillFixture } from "../cards/classicplus/jleasePack.ts";
import { puzzleBoxFixture } from "../cards/classicplus/joggsBox.ts";
import { dustRouletteFixture } from "../cards/vainglorious/arcaneDust.ts";
import { jackpotFlipsFixture } from "../cards/vaingloriousplus/goBig.ts";
import { giftBoxesFixture } from "../cards/classicplus/kysGift.ts";
import { slateTestFixture } from "../cards/classicplus/kysTest.ts";
import { lineupFixture } from "../cards/classicplus/league.ts";
import { hungryPotFixture } from "../cards/classicplus/legion.ts";
import { sealedEnvelopeFixture } from "../cards/classicplus/lobbyist.ts";
import { coinCallFixture } from "../cards/classicplus/midLoser.ts";
import { pancakeTrayFixture } from "../cards/classicplus/mommyBarker.ts";
import { pancakeFlipFixture } from "../cards/classicplus/motherPancake.ts";
import { vineRipenFixture } from "../cards/classicplus/mythicGrape.ts";
import { sepiaPortalFixture } from "../cards/classicplus/portal.ts";
import { flourCloudFixture } from "../cards/classicplus/powderSpray.ts";
import { sighMendFixture } from "../cards/classicplus/supportLoser.ts";
import { stairGlueFixture } from "../cards/classicplus/twiceForward.ts";
import { waffleGridFixture } from "../cards/classicplus/waffleShell.ts";
import { drumBeatFixture } from "../cards/classicplus/wardrum.ts";
import { zealotCycloneFixture } from "../cards/classicplus/zealotism.ts";
import { brushSealFixture } from "../cards/meditative/aestheticizeTheGame.ts";
import { aiGirlfriendFixture } from "../cards/meditative/aiGirlfriend.ts";
import { alternateFateFixture } from "../cards/meditative/alternateFate.ts";
import { alunethFixture } from "../cards/meditative/aluneth.ts";
import { jadeDieFixture } from "../cards/meditative/callToChaos.ts";
import { fleaMarketFixture } from "../cards/meditative/cnFleaMarket.ts";
import { cnGolemFixture } from "../cards/meditative/cnGolem.ts";
import { devinBotFixture } from "../cards/meditative/devinBot.ts";
import { doubleHeaderFixture } from "../cards/meditative/doubleHeader.ts";
import { everGrowingTreeFixture } from "../cards/meditative/everGrowingTree.ts";
import { blueprintsFixture } from "../cards/meditative/evilBlueprints.ts";
import { fengShuiFixture } from "../cards/meditative/fengShui.ts";
import { introspectionFixture } from "../cards/meditative/introspection.ts";
import { jadeBeautyFixture } from "../cards/meditative/jadeBeauty.ts";
import { jlockeedHqFixture } from "../cards/meditative/jlockeedHq.ts";
import { keenusKeysFixture } from "../cards/meditative/keymasterKeenus.ts";
import { knowledgeBreakerFixture } from "../cards/meditative/knowledgeBreaker.ts";
import { breakerPrimeFixture } from "../cards/meditative/knowledgeBreakerPrime.ts";
import { paretoFixture } from "../cards/meditative/paretoOptimality.ts";
import { prisonFixture } from "../cards/meditative/prison.ts";
import { summitAscentFixture } from "../cards/meditative/reachTheSummit.ts";
import { redJadeFixture } from "../cards/meditative/redJade.ts";
import { skullJnariFixture } from "../cards/meditative/skullOfJnari.ts";
import { taotieFixture } from "../cards/meditative/taotie.ts";
import { tatchesFixture } from "../cards/meditative/tatchesTheTotem.ts";
import { touchedByKyFixture } from "../cards/meditative/touchedByKy.ts";
import { trueCraftFixture } from "../cards/meditative/trueCraftACard.ts";
import { yileGptFixture } from "../cards/meditative/yileGpt.ts";
import { yilePrimeFixture } from "../cards/meditative/yileGptPrime.ts";
import { yileVirusFixture } from "../cards/meditative/yilesVirus.ts";
import { edgeFleeFixture, starscapeJumpFixture } from "../cards/stinkyscape/alteranReach.ts";
import { stinkCloudFixture, tabletopTiltFixture } from "../cards/stinkyscape/chaosCalls.ts";
import { freshJackCometFixture } from "../cards/stinkyscape/freshJack.ts";
import { blobDrumFixture, dataPacketFixture, primeConductFixture } from "../cards/stinkyscape/in33dh3.ts";
import { jobInterviewFixture, paydayFixture } from "../cards/stinkyscape/jobApplication.ts";
import { balthasarCradleFixture, casperKissFixture, melchiorTallyFixture } from "../cards/stinkyscape/magi.ts";
import { giftShopFixture } from "../cards/stinkyscape/megabase.ts";
import { narcorDustFixture, redNarcorHumFixture } from "../cards/stinkyscape/narcor.ts";
import { sanctumEchoFixture } from "../cards/stinkyscape/sanctum.ts";
import { scornSweepFixture } from "../cards/stinkyscape/scornboi.ts";
import { shockwaveLectureFixture } from "../cards/stinkyscape/shockwave447.ts";
import { stimmyDropFixture } from "../cards/stinkyscape/stimmycheck.ts";
import { chaosOrbFixture } from "../cards/stinkyscape/wildar.ts";
import type { EntranceKey } from "../cards/recipe.ts";
import { ASSAULT_MYTHIC_FIXTURES } from "../cards/infiniteassault/mythics.ts";
import { STINKYSCAPE_SIGNATURE_BOARDS, STINKYSCAPE_SIGNATURE_FIXTURES } from "../cards/stinkyscape/signatureFixtures.ts";
import { fleetBoard } from "../cards/stinkyscape/starshipSignatures.ts";
import { FX_CARD_TABLE, type FxCardEntry } from "../cards/tables.ts";
import { FX_NEXT_REFRESH_MODIFIER_ID } from "../constants.ts";
import { paletteLook, type FxPalette } from "../flavors.ts";
import { createFxMemory } from "../memory.ts";
import type { SetPieceKey } from "../setPieceKeys.ts";
import { SYSTEM_MOMENTS, type SystemMoment } from "../systemMoments.ts";
import { TERMINUS_IDS } from "../terminus/ids.ts";
import type { FxCue } from "../types.ts";
import { planMotif } from "./index.ts";
import { isDrawnMotif, type DrawnMotif, type FxCardHook } from "./names.ts";

/** R2797000: the lane Imitated Instrumentality's first Field Spell boots in (the next two take the next lanes), and Drone Core X's Battleship's. */
const GALLERY_MAGI_LANE = 3;
const GALLERY_WARP_LANE = 3;

/** R2797000: the backrow lane a Trap the gallery plays fires from, the first, where a Field Trap stands (`galleryFieldView`). */
const GALLERY_TRAP_LANE = 1;

/** Whether a card of `type` fires as a Trap does (R2797000: its `cast` plays from its `trapFired`). */
function isTrapType(type: string | undefined): boolean {
  return type === "Trap" || type === "Field Trap";
}

export { SYSTEM_MOMENTS, type SystemMoment };

/** The instance id the gallery's card plays under; the n-th play takes `-n` after it, so each is new to the board. */
export const GALLERY_CARD_ID = "fx-gallery-card";

/** The instance id of the gallery's n-th card play. */
export function galleryPlayId(n: number): string {
  return n === 0 ? GALLERY_CARD_ID : `${GALLERY_CARD_ID}-${String(n)}`;
}

/** R2785000: the key of the gallery's fixture set piece. */
export const GALLERY_SET_PIECE = "fixture";

/** R3400001: the outcome the gallery's Call to Chaos (Training-Grounds Edition) rolls, as the engine names it. */
const GALLERY_CHAOS_EFFECT = "Summon a Training-Grounds Golem";

/** #2798: Stinkyscape #68 Stratos, the Unit Stratos Swarm fills a board with. */
const STRATOS = "stinkyscape-068";

/**
 * R2785000: the gallery's fixture set piece: the entry holding the play of `instanceId` claims the set
 * piece's default beat, as a card or a system of issue #2782 will claim its own.
 */
export function gallerySetPiece(instanceId: string): SetPieceClaimer {
  return (entry) =>
    entry.events.some((event) => event.type === "cardPlayed" && event.instanceId === instanceId)
      ? { key: GALLERY_SET_PIECE, holdMs: SET_PIECE_HOLD_MS }
      : null;
}

type UnitOf = NonNullable<PlayerView["you"]["units"][number]>;

function unitsOf(side: PlayerView["you"]): UnitOf[] {
  return side.units.filter((unit): unit is UnitOf => unit !== null);
}

/**
 * One motif's fixture events, as `player` would deal them from `sourceId` on `view`: bolt and scorch hit
 * the first enemy unit, volley the first three, barrage rains six hits over four units and the hero,
 * nova blasts every enemy unit, lance hits lane 3, wipe destroys every
 * unit, vanish exiles the second enemy unit, negate counters a card, drain streams from the enemy hero
 * into its first unit, bless buffs and curse degrades the viewer's first unit,
 * conjure and rise summon a token, offering sinks the viewer's first unit as a cost, shift
 * swaps the board, bind locks an enemy zone, tether takes the first enemy unit, transmute
 * turns the viewer's third unit into a token, flight draws a card, mana
 * refills the viewer's crystals, tithe discounts the viewer's first hand card, tally ticks a counter,
 * snap fires a hidden trap, send puts a card in the hand, radiance makes the viewer's first hand card
 * Radiant and mend heals the viewer's first unit. Deal (#2796) adds a card to the player's hand and
 * shuffles a hidden one into their deck, seal lays a modifier on the enemy seat, recall (R2794000)
 * returns a card to the hand, and hex (R2797000) freezes the first enemy unit.
 */
export function motifFixture(motif: DrawnMotif, view: PlayerView, sourceId: string | null, player: PlayerId): GameEvent[] {
  const enemy = player === view.viewer ? view.opponent : view.you;
  const foes = unitsOf(enemy);
  const damage = (targetId: string, amount: number): GameEvent => ({ type: "damage", sourceId, targetId, amount, combat: false });
  const ids = foes.map((unit) => unit.instanceId);
  switch (motif) {
    case "bolt":
    case "scorch":
      return ids.slice(0, 1).map((id) => damage(id, 3));
    case "volley":
      return ids.slice(0, 3).map((id) => damage(id, 2));
    case "barrage": {
      const targets = [...ids.slice(0, 4), `hero-${enemy.player}`];
      return Array.from({ length: 6 }, (_, k) => damage(targets[k % targets.length] ?? "", 1));
    }
    case "nova":
      return ids.map((id) => damage(id, 2));
    case "lance": {
      const lane3 = enemy.units[2];
      return lane3 === null || lane3 === undefined ? [] : [damage(lane3.instanceId, 4)];
    }
    case "wipe":
      return [...unitsOf(view.you), ...foes].map((unit) => ({
        type: "destroyed",
        instanceId: unit.instanceId,
        defId: unit.defId,
        owner: unit.owner,
        controller: unit.controller,
        attack: unit.attack,
        maxHealth: unit.maxHealth,
        killerId: null,
      }));
    case "vanish":
      return foes.slice(1, 2).map((unit) => ({ type: "exiled", instanceId: unit.instanceId, defId: unit.defId, owner: unit.owner }));
    case "negate":
      return [{ type: "countered", player: enemy.player, instanceId: "fx-gallery-countered", defId: "core-016", byInstanceId: null, to: "graveyard" }];
    case "drain": {
      const foe = foes[0];
      if (foe === undefined) return [];
      return [
        { type: "healthLost", player: enemy.player, amount: 3 },
        { type: "healed", targetId: foe.instanceId, amount: 2 },
      ];
    }
    case "bless": {
      const mine = unitsOf(view.you)[0];
      return mine === undefined ? [] : [{ type: "buffed", instanceId: mine.instanceId, attack: 1, health: 1 }];
    }
    case "curse": {
      const mine = unitsOf(view.you)[0];
      return mine === undefined ? [] : [{ type: "degraded", instanceId: mine.instanceId, defId: mine.defId, change: { kind: "stats", attack: -1, health: -1 } }];
    }
    case "conjure":
    case "rise":
      return [{ type: "summoned", player, instanceId: "fx-conjured", defId: "token-sheep", row: "units", lane: 1 }];
    case "offering": {
      const mine = unitsOf(view.you)[0];
      return mine === undefined
        ? []
        : [
            {
              type: "destroyed",
              instanceId: mine.instanceId,
              defId: mine.defId,
              owner: mine.owner,
              controller: mine.controller,
              attack: mine.attack,
              maxHealth: mine.maxHealth,
              killerId: null,
            },
          ];
    }
    case "shift":
      return [{ type: "swapped", what: "board" }];
    case "bind":
      return [{ type: "locked", player: enemy.player, row: "units", lane: 2 }];
    case "tether": {
      const foe = foes[0];
      return foe === undefined ? [] : [{ type: "controlChanged", instanceId: foe.instanceId, controller: view.viewer, row: "units", lane: 4 }];
    }
    case "transmute": {
      const mine = unitsOf(view.you)[2] ?? unitsOf(view.you)[0];
      return mine === undefined
        ? []
        : [{ type: "transformed", instanceId: mine.instanceId, fromDefId: mine.defId, toDefId: "token-sheep", newInstanceId: "fx-double" }];
    }
    case "flight":
      return [{ type: "drawn", player, instanceId: "fx-drawn", defId: "core-055" }];
    case "mana":
      return [{ type: "manaChanged", player, current: 4, max: 4 }];
    case "tithe": {
      const hand = Array.isArray(view.you.hand) ? view.you.hand[0] : undefined;
      return hand === undefined ? [] : [{ type: "costChanged", instanceId: hand.instanceId, cost: 0 }];
    }
    case "tally": {
      const mine = unitsOf(view.you)[2] ?? unitsOf(view.you)[0];
      return mine === undefined ? [] : [{ type: "counterChanged", instanceId: mine.instanceId, counter: "grade", value: 1 }];
    }
    case "snap":
      return [{ type: "trapFired", instanceId: "hidden", defId: "hidden", controller: enemy.player, row: "backrow", lane: 4 }];
    case "send":
      return [{ type: "addedToHand", player, instanceId: "fx-added", defId: "core-055" }];
    case "radiance": {
      const hand = Array.isArray(view.you.hand) ? view.you.hand[0] : undefined;
      return hand === undefined ? [] : [{ type: "radiantSet", instanceId: hand.instanceId, defId: hand.defId, zone: { z: "hand", player: view.viewer } }];
    }
    case "mend": {
      const mine = unitsOf(view.you)[0];
      return mine === undefined ? [] : [{ type: "healed", targetId: mine.instanceId, amount: 3 }];
    }
    case "deal":
      return [
        { type: "addedToHand", player, instanceId: "fx-dealt", defId: "core-055" },
        { type: "shuffledIn", player, instanceId: "hidden", defId: "hidden", position: 0 },
      ];
    case "seal":
      return [{ type: "modifierChanged", player: enemy.player, modifierId: "fx-sealed", added: true }];
    case "recall":
      return [{ type: "addedToHand", player, instanceId: "fx-recalled", defId: "core-003" }];
    case "hex": {
      const foe = foes[0];
      return foe === undefined ? [] : [{ type: "marked", instanceId: foe.instanceId, mark: "frozen", color: "cyan", added: true }];
    }
  }
}

/** The entry the runner would give `events`: its first event's row, its duration over the effects speed (R201). */
export function galleryEntry(events: readonly GameEvent[], view: PlayerView, speed = 1): AnimationEntry {
  const type = events[0]?.type ?? "damage";
  return { events, type, durationMs: scaleForSpeed(animationRow(type)?.durationMs ?? 0, speed), frames: new Map(), view };
}

/** The source the gallery's shots fly from: the viewer's first unit. */
export function gallerySource(view: PlayerView): string | null {
  return unitsOf(view.you)[0]?.instanceId ?? null;
}

/** One motif in one palette at one scale, on its fixture, as a card of that scale would play it. */
export function galleryCues(motif: DrawnMotif, palette: FxPalette, scale: number, view: PlayerView, intensity: number, speed = 1): FxCue[] {
  const entry = galleryEntry(motifFixture(motif, view, gallerySource(view), view.viewer), view, speed);
  const look = paletteLook(palette);
  if (look === undefined) return [];
  const spec = { motif, look, scale: scale * intensity, row: "replace" } as const;
  return planMotif(spec, entry, view, { intensity, card: () => undefined, memory: createFxMemory() });
}

/**
 * One system moment's fixture events off `fullBoardView` ids (own units, hand, heroes), mirroring
 * `motifFixture`: a quest ticks and completes on the viewer's third unit, jade and credits tick by
 * the hero, Market lots move between the hero, the Marketplace and the hand, ballots drop from the
 * viewer's first unit onto its hero, and the transform family transmutes the viewer's third unit.
 */
export function systemMomentFixture(moment: SystemMoment, view: PlayerView): GameEvent[] {
  const mine = unitsOf(view.you);
  const third = mine[2] ?? mine[0];
  const first = mine[0];
  const foe = unitsOf(view.opponent)[0];
  const hand = Array.isArray(view.you.hand) ? view.you.hand[0] : undefined;
  switch (moment) {
    case "questProgressed":
      return third === undefined ? [] : [{ type: "questProgressed", player: view.viewer, instanceId: third.instanceId, quest: "fx-quest", progress: 1, goal: 3 }];
    case "questCompleted":
      return third === undefined ? [] : [{ type: "questCompleted", player: view.viewer, instanceId: third.instanceId, quest: "fx-quest" }];
    case "jadeChanged":
      return [{ type: "jadeChanged", player: view.viewer, value: 3 }];
    case "marketCreditsChanged":
      return [{ type: "marketCreditsChanged", player: view.viewer, value: 5 }];
    case "marketBought":
      return [{ type: "marketBought", player: view.viewer, instanceId: "fx-bought", defId: "core-002", credits: 2 }];
    case "marketSold":
      return [{ type: "marketSold", player: view.viewer, instanceId: hand?.instanceId ?? "fx-sold", defId: hand?.defId ?? "core-002", credits: 1 }];
    case "voteCast":
      return first === undefined
        ? []
        : [{ type: "voteCast", player: view.viewer, instanceId: first.instanceId, defId: first.defId, votes: 1, needed: 3 }];
    case "votedOut":
      return first === undefined ? [] : [{ type: "votedOut", player: view.opponent.player, ballots: [{ instanceId: first.instanceId, defId: first.defId }] }];
    case "starscapeTravelled":
      return [{ type: "starscapeTravelled", player: view.viewer, node: 1, reward: "draw" }];
    case "fled":
      return [{ type: "fled", player: view.opponent.player, opponent: "draw" }];
    case "glitched":
      return [{ type: "glitched", player: view.viewer, outcome: "swap" }];
    case "awakened":
      return third === undefined ? [] : [{ type: "awakened", player: view.viewer, instanceId: third.instanceId, defId: third.defId }];
    case "boardReplaced":
      return [{ type: "boardReplaced", player: view.viewer }];
    case "rolledBack":
      return [{ type: "rolledBack", player: view.viewer, turnsAgo: 1, sides: [view.viewer] }];
    case "fengShui":
      return first === undefined || foe === undefined
        ? []
        : [{ type: "fengShui", instanceId: first.instanceId, sourceId: foe.instanceId, player: view.viewer, outcome: "positive" }];
    case "transformed":
      return third === undefined
        ? []
        : [{ type: "transformed", instanceId: third.instanceId, fromDefId: third.defId, toDefId: "token-sheep", newInstanceId: "fx-double" }];
    case "fused": {
      const second = mine[1];
      return first === undefined || second === undefined
        ? []
        : [{ type: "fused", instanceIds: [first.instanceId, second.instanceId], resultInstanceId: "fx-fused", defId: "core-088" }];
    }
    case "upgraded":
      return third === undefined
        ? []
        : [{ type: "upgraded", instanceId: third.instanceId, defId: third.defId, change: { kind: "stats", attack: 1, health: 1 } }];
    case "degraded":
      return third === undefined
        ? []
        : [{ type: "degraded", instanceId: third.instanceId, defId: third.defId, change: { kind: "stats", attack: -1, health: -1 } }];
  }
}

/**
 * #2793: how the gallery plays a card's table entry. `board` is a motif on its play (`cast`, `cry`),
 * played through the board's effects layer as the card resolves; R2797000 `hook` a motif on a `death`,
 * `trigger` or `activate` hook, played the same way from the hook's own marker under the play; `recipe`
 * a bespoke card recipe on its fixture; `entrance` (R2794000, R3332000) an entry of an entrance alone,
 * played as its card lands; `setPiece` a board clear's set piece on the wipe fixture (R3338000: a
 * Terminus card's on its own, `SET_PIECE_FIXTURES`); `aura` an entry with only an aura, which stands
 * while the card does.
 */
export type GalleryCardPlay =
  | { kind: "board"; motif: DrawnMotif }
  | { kind: "hook"; hook: GalleryHook; motif: DrawnMotif }
  | { kind: "recipe"; key: CardRecipeKey }
  | { kind: "entrance"; key: EntranceKey }
  | { kind: "setPiece"; key: SetPieceKey }
  | { kind: "aura" };

/** The hooks besides the play's, in the order the gallery picks one. */
const GALLERY_HOOKS = ["death", "trigger", "activate"] as const satisfies readonly FxCardHook[];

type GalleryHook = (typeof GALLERY_HOOKS)[number];

/** R2797000: the marker each hook the gallery plays opens its entry with (a Whenever stands for every trigger). */
const GALLERY_HOOK_KINDS = { death: "death", trigger: "whenever", activate: "activate" } as const satisfies Readonly<Record<GalleryHook, string>>;

/**
 * #2793: how the gallery plays `entry`, or null for a `none` entry. A motif on the play wins over the
 * other hooks, any hook over an entrance (R3332000), an entrance over an aura.
 */
export function galleryPlayOf(defId: string, entry: FxCardEntry): GalleryCardPlay | null {
  switch (entry.kind) {
    case "none":
      return null;
    case "bespoke":
      return { kind: "recipe", key: entry.key };
    case "setPiece":
      return { kind: "setPiece", key: entry.key };
    case "hooks": {
      const play = entry.hooks.cast ?? entry.hooks.cry;
      if (play !== undefined && isDrawnMotif(play.motif)) return { kind: "board", motif: play.motif };
      for (const hook of GALLERY_HOOKS) {
        const spec = entry.hooks[hook];
        if (spec === undefined || !isDrawnMotif(spec.motif)) continue;
        return { kind: "hook", hook, motif: spec.motif };
      }
      if (entry.entrance !== undefined) return { kind: "entrance", key: entry.entrance };
      return entry.aura === undefined ? null : { kind: "aura" };
    }
  }
}

/**
 * #2793: each card recipe's fixture events, as `player` would see its play of `instanceId` resolve on
 * `view`: Hinder adds the next-refresh rider to the other player, Blood Ridden Glowy Jelly Bean makes the
 * viewer's first hand card Radiant at a life price, Crushing Walls takes wipe's fixture, Transmogulate
 * turns the viewer's first hand card into a Legendary, Zephrys adds its card to the hand and Craft a
 * Card adds its crafted card, then fuses it. R2795000: Rollback rolls both sides back a turn, KY's
 * Constant changes the cost of the viewer's first hand card, and Book of Pain discards two of the other
 * player's cards. #2796: Auspicious Rock costs its caster 2 and rolls a Jade into the hand, Spiritually
 * 中国 turns every one of the viewer's hand cards into one CN card and summons a CN Unit, and Harmony
 * Spirit sets every unit to 3/3. R2797000: Imitated Instrumentality summons its three Field Spells and
 * Drone Core X its Battleship. #2798: iKwzki Duos
 * with the player's first unit, Flash Freeze freezes every unit on both sides and Stratos Swarm fills
 * the player's empty zones with Stratos (its first unit zone, a full board having none). #2799:
 * Celestial Caller summons a Sun in lane 2 and a Moon in lane 4, Dino-size sets the viewer's first unit
 * to 10/10 and Goetzmann Game Design adds its card. R3400001: Bob's Plan adds Reach the Summit and its
 * Base Camp, Bob freezes every enemy Unit, Scratch Pad adds its crafted card and exiles itself, Seance adds
 * a copy of the first enemy Unit, Tutorial Master adds three cards and Call to Chaos (Training-Grounds
 * Edition) rolls its Golem. R2794000: Classic's Flourishes take their own
 * fixtures (fx/cards/classic/): Book of Heal heals the viewer's first unit, Recycle shuffles two cards
 * into the deck and draws one, and King Wagtoggle swaps the decks. R3334004: Preemptive Strike wakes its
 * player's Dormant Starship, which the board does not show, so its brand falls on the hero. R3402001: Silly
 * Silas's Cry rotates the field left, handing the other side's first unit over; Unlicensed Experimentation
 * fires and fuses that unit onto the viewer's second; Pocket Chaos swaps the boards and hands the other
 * player a hidden card; Combo-Index's end-of-turn trigger raises its grade (the engine's `counterChanged` of
 * it) and adds a card; Call to Chaos rolls a draw; My Pawn fires and cancels the other side's first unit's
 * attack; and Heroic Power is activated, drawing its caster a card (its dart and its sprinter are the other
 * powers, which its tests plan). R3407000: Stinkyscape part two's signatures take their modules' own
 * (fx/cards/stinkyscape/), each told the card it plays (`defId`), so a hook's marker names it.
 * R3395000: Stinkyscape 001 to 090's signatures take theirs from fx/cards/stinkyscape/signatureFixtures.ts.
 */
/** R3402001: the grade Combo-Index's gallery trigger raises it to, D (the engine counts E as 1, combo_index.rs). */
const GALLERY_GRADE_D = 2;

export const RECIPE_FIXTURES: { readonly [K in CardRecipeKey]: (view: PlayerView, instanceId: string, player: PlayerId, defId?: string) => GameEvent[] } = {
  manaCrack: (_view, _instanceId, player) => [{ type: "modifierChanged", player: player === "p1" ? "p2" : "p1", modifierId: FX_NEXT_REFRESH_MODIFIER_ID, added: true }],
  bloodDrain: (view, instanceId, player) => [...motifFixture("radiance", view, instanceId, player), { type: "healthLost", player, amount: 3 }],
  crushingWalls: (view, instanceId, player) => motifFixture("wipe", view, instanceId, player),
  legendaryTide: (view) => {
    const hand = Array.isArray(view.you.hand) ? view.you.hand[0] : undefined;
    return hand === undefined
      ? []
      : [{ type: "transformed", instanceId: hand.instanceId, fromDefId: hand.defId, toDefId: "core-052", newInstanceId: hand.instanceId }];
  },
  perfectWish: (_view, _instanceId, player) => [{ type: "addedToHand", player, instanceId: "fx-wished", defId: "core-055" }],
  fusionForge: (_view, _instanceId, player) => [
    { type: "addedToHand", player, instanceId: "fx-fused", defId: "core-055" },
    { type: "fused", instanceIds: ["fx-half-a", "fx-half-b"], resultInstanceId: "fx-fused", defId: "core-055" },
  ],
  rollbackSweep: (view, _instanceId, player) => [{ type: "rolledBack", player, turnsAgo: 1, sides: [view.you.player, view.opponent.player] }],
  constantStamp: (view) => {
    const hand = Array.isArray(view.you.hand) ? view.you.hand[0] : undefined;
    return hand === undefined ? [] : [{ type: "numberChanged", instanceId: hand.instanceId, defId: hand.defId, key: "cost", value: 3 }];
  },
  inkTear: (_view, _instanceId, player) => {
    const owner = player === "p1" ? "p2" : "p1";
    return [
      { type: "discarded", instanceId: "fx-discarded-1", defId: "core-055", owner },
      { type: "discarded", instanceId: "fx-discarded-2", defId: "core-002", owner },
    ];
  },
  jadeCrack: (_view, _instanceId, player) => [
    { type: "healthLost", player, amount: 2 },
    { type: "addedToHand", player, instanceId: "fx-jade", defId: "meditative-039-2" },
  ],
  // R2803000: Fortify Mind's judged guess, as `glimpse` drew it: the prediction judged on the badge.
  mindJudge: (_view, _instanceId, player) => [
    { type: "predicted", player, secretId: "fx-secret", guess: "attack", outcome: "won" },
    { type: "secretRevealed", player, secretId: "fx-secret", choice: "attack" },
  ],
  cnSweep: (view, _instanceId, player) => {
    const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
    return [
      ...hand.map((card, k): GameEvent => ({
        type: "transformed",
        instanceId: card.instanceId,
        fromDefId: card.defId,
        toDefId: "meditative-036",
        newInstanceId: `fx-cn-${String(k)}`,
      })),
      { type: "summoned", player, instanceId: "fx-cn-unit", defId: "meditative-041", row: "units", lane: 1 },
    ];
  },
  harmonyWave: (view) =>
    [...unitsOf(view.you), ...unitsOf(view.opponent)].flatMap((unit): GameEvent[] => [
      { type: "numberChanged", instanceId: unit.instanceId, defId: unit.defId, key: "attack", value: 3 },
      { type: "numberChanged", instanceId: unit.instanceId, defId: unit.defId, key: "health", value: 3 },
    ]),
  // R3337002: a find, which the owner's seat reads as Anomaly Found!; R3337003: the call, and the Wormhole it lays.
  probeScan: (_view, _instanceId, player) => [{ type: "addedToHand", player, instanceId: "fx-anomaly-found", defId: ANOMALY_FOUND_ID }],
  anomalyCall: (_view, _instanceId, player) => [{ type: "boardReplaced", player, anomaly: "WH" }],
  magiBoot: (_view, _instanceId, player) =>
    (["stinkyscape-018-1", "stinkyscape-018-2", "stinkyscape-018-3"] as const).map((defId, k) => ({
      type: "summoned" as const,
      player,
      instanceId: `fx-magi-${k + 1}`,
      defId,
      row: "backrow" as const,
      lane: GALLERY_MAGI_LANE + k,
    })),
  // R3336000: the Drone Battleship's three layers, summoned bottom first into one zone (R1842000).
  battleshipWarp: (_view, _instanceId, player) =>
    (["stinkyscape-t-meltdown-layer", "stinkyscape-t-propagation-layer", "stinkyscape-t-shield-layer"] as const).map((defId, k) => ({
      type: "summoned" as const,
      player,
      instanceId: `fx-battleship-${k + 1}`,
      defId,
      row: "units" as const,
      lane: GALLERY_WARP_LANE,
    })),
  duoBond: (view, _instanceId, player) => {
    const mine = unitsOf(player === view.viewer ? view.you : view.opponent)[0];
    return mine === undefined ? [] : [{ type: "marked", instanceId: mine.instanceId, mark: DUO_MARK, color: DUO_MARK_COLOR, added: true }];
  },
  flashFreeze: (view) =>
    [...unitsOf(view.you), ...unitsOf(view.opponent)].map((unit) => ({ type: "marked", instanceId: unit.instanceId, mark: FROZEN_MARK, color: FROZEN_MARK_COLOR, added: true })),
  preemptiveStrike: (_view, _instanceId, player) => [{ type: "awakened", player, instanceId: "fx-starship", defId: DORMANT_STARSHIP_ID }],
  stratosSwarm: (view, _instanceId, player) => {
    const side = player === view.viewer ? view.you : view.opponent;
    const open = (row: "units" | "backrow", zones: readonly unknown[]): { row: "units" | "backrow"; lane: number }[] =>
      zones.flatMap((zone, k) => (zone === null ? [{ row, lane: k + 1 }] : []));
    const zones = [...open("units", side.units), ...open("backrow", side.backrow)];
    return (zones.length === 0 ? [{ row: "units" as const, lane: 1 }] : zones).map(({ row, lane }) => ({
      type: "summoned",
      player,
      instanceId: `fx-stratos-${row}-${String(lane)}`,
      defId: STRATOS,
      row,
      lane,
    }));
  },
  celestialCall: (_view, _instanceId, player) => [
    { type: "summoned", player, instanceId: "fx-sun", defId: "traininggrounds-006", row: "units", lane: 2 },
    { type: "summoned", player, instanceId: "fx-moon", defId: "traininggrounds-007", row: "units", lane: 4 },
  ],
  dinoStomp: (view) => {
    const mine = unitsOf(view.you)[0];
    return mine === undefined
      ? []
      : [
          { type: "numberChanged", instanceId: mine.instanceId, defId: mine.defId, key: "attack", value: 10 },
          { type: "numberChanged", instanceId: mine.instanceId, defId: mine.defId, key: "health", value: 10 },
        ];
  },
  gameDesign: (_view, _instanceId, player) => [{ type: "addedToHand", player, instanceId: "fx-designed", defId: "core-055" }],
  // R3400001: the signatures' own fixtures.
  bobsPlan: (_view, _instanceId, player) => [
    { type: "addedToHand", player, instanceId: "fx-wincon", defId: "meditative-008" },
    { type: "addedToHand", player, instanceId: "fx-plan", defId: "meditativeplus-001-1" },
  ],
  bobSoldier: (view, _instanceId, player) =>
    unitsOf(player === view.viewer ? view.opponent : view.you).map((unit) => ({ type: "marked", instanceId: unit.instanceId, mark: FROZEN_MARK, color: FROZEN_MARK_COLOR, added: true })),
  scratchPad: (_view, instanceId, player) => [
    { type: "addedToHand", player, instanceId: "fx-crafted", defId: "core-055" },
    { type: "exiled", instanceId, defId: "meditativeplus-026", owner: player },
  ],
  seance: (view, _instanceId, player) => {
    const foe = unitsOf(player === view.viewer ? view.opponent : view.you)[0];
    return [{ type: "addedToHand", player, instanceId: "fx-double", defId: foe?.defId ?? "core-003" }];
  },
  tutorialMaster: (_view, _instanceId, player) =>
    ["core-002", "core-003", "core-055"].map((defId, k) => ({ type: "addedToHand", player, instanceId: `fx-lesson-${String(k + 1)}`, defId })),
  chaosDice: (_view, instanceId, player) => [{ type: "chaosRolled", player, instanceId, defId: "traininggrounds-039", effects: [GALLERY_CHAOS_EFFECT] }],
  // R3405001: Meditative's signatures' own, each beside its recipe (fx/cards/meditative/).
  introspection: introspectionFixture,
  summitAscent: summitAscentFixture,
  doubleHeader: doubleHeaderFixture,
  trueCraft: trueCraftFixture,
  brushSeal: brushSealFixture,
  alternateFate: alternateFateFixture,
  redJade: redJadeFixture,
  jadeBeauty: jadeBeautyFixture,
  fengShui: fengShuiFixture,
  fleaMarket: fleaMarketFixture,
  knowledgeBreaker: knowledgeBreakerFixture,
  breakerPrime: breakerPrimeFixture,
  taotie: taotieFixture,
  yileGpt: yileGptFixture,
  yilePrime: yilePrimeFixture,
  yileVirus: yileVirusFixture,
  aiGirlfriend: aiGirlfriendFixture,
  devinBot: devinBotFixture,
  skullJnari: skullJnariFixture,
  keenusKeys: keenusKeysFixture,
  pareto: paretoFixture,
  everGrowingTree: everGrowingTreeFixture,
  touchedByKy: touchedByKyFixture,
  aluneth: alunethFixture,
  tatches: tatchesFixture,
  jadeDie: jadeDieFixture,
  cnGolem: cnGolemFixture,
  blueprints: blueprintsFixture,
  prison: prisonFixture,
  jlockeedHq: jlockeedHqFixture,
  pageMend: pageMendFixture,
  recycleLoop: recycleLoopFixture,
  crownSwap: crownSwapFixture,
  // R3389001: Classic's signatures, each on its own fixture (fx/cards/classic/); BOOM! Big Max's Crater
  // Locks the zone the gallery lands it in.
  palantirGaze: palantirGazeFixture,
  sceptreLocket: sceptreLocketFixture,
  taxSeizure: taxSeizureFixture,
  secondGust: secondGustFixture,
  webRedirect: webRedirectFixture,
  graveRise: graveRiseFixture,
  glitchOut: glitchOutFixture,
  titanLeaf: titanLeafFixture,
  tyrantCommand: tyrantCommandFixture,
  craterLock: (_view, _instanceId, player) => [{ type: "locked", player, row: "units", lane: GALLERY_ENTRANCE_LANE }],
  shrineDescent: shrineDescentFixture,
  // R3402001: Core's signatures, each on the fewest events its beats read, with ids off the view.
  mirrorballShuffle: (view) => {
    const foe = unitsOf(view.opponent)[0];
    return [
      { type: "rotated", direction: "left" },
      ...(foe === undefined ? [] : [{ type: "controlChanged", instanceId: foe.instanceId, controller: view.viewer, row: "units", lane: 1 } satisfies GameEvent]),
    ];
  },
  clampWeld: (view, instanceId, player) => {
    const foe = unitsOf(view.opponent)[0];
    const mine = unitsOf(view.you)[1];
    const fired: GameEvent = { type: "trapFired", instanceId, defId: "core-085", controller: player, row: "backrow", lane: GALLERY_TRAP_LANE };
    return foe === undefined || mine === undefined
      ? [fired]
      : [fired, { type: "fused", instanceIds: [foe.instanceId, mine.instanceId], resultInstanceId: mine.instanceId, defId: mine.defId }];
  },
  pocketSwap: (_view, _instanceId, player) => [
    { type: "swapped", what: "board" },
    { type: "addedToHand", player: player === "p1" ? "p2" : "p1", instanceId: "hidden", defId: "hidden" },
  ],
  gradeRings: (_view, instanceId, player) => [
    { type: "hookResolving", sourceId: instanceId, defId: "core-093", controller: player, hook: "endOfTurn" },
    { type: "counterChanged", instanceId, counter: "grade", value: GALLERY_GRADE_D },
    { type: "addedToHand", player, instanceId: "fx-graded", defId: "core-055" },
  ],
  chaosReels: (_view, instanceId, player) => [{ type: "chaosRolled", player, instanceId, defId: "core-095", effects: ["draw"] }],
  pawnStrings: (view, instanceId, player) => {
    const foe = unitsOf(view.opponent)[0];
    const fired: GameEvent = { type: "trapFired", instanceId, defId: "core-096", controller: player, row: "backrow", lane: GALLERY_TRAP_LANE };
    return foe === undefined ? [fired] : [fired, { type: "attackCancelled", attackerId: foe.instanceId, targetId: `hero-${player}`, byInstanceId: instanceId }];
  },
  // In the engine's order: an Activate's `activated` comes before its hook's marker (activate.rs).
  heroicDoors: (_view, instanceId, player) => [
    { type: "activated", player, instanceId, defId: "core-098", ability: "power" },
    { type: "hookResolving", sourceId: instanceId, defId: "core-098", controller: player, hook: "activate" },
    { type: "drawn", player, instanceId: "fx-power-drawn", defId: "core-003" },
  ],
  // R3407000: Stinkyscape part two's signatures, each on its module's own fixture (fx/cards/stinkyscape/).
  melchiorTally: melchiorTallyFixture,
  balthasarCradle: balthasarCradleFixture,
  casperKiss: casperKissFixture,
  freshJackComet: freshJackCometFixture,
  shockwaveLecture: shockwaveLectureFixture,
  jobInterview: jobInterviewFixture,
  payday: paydayFixture,
  scornSweep: scornSweepFixture,
  giftShop: giftShopFixture,
  dataPacket: dataPacketFixture,
  primeConduct: primeConductFixture,
  blobDrum: blobDrumFixture,
  starscapeJump: starscapeJumpFixture,
  edgeFlee: edgeFleeFixture,
  chaosOrb: chaosOrbFixture,
  stinkCloud: stinkCloudFixture,
  tabletopTilt: tabletopTiltFixture,
  sanctumEcho: sanctumEchoFixture,
  stimmyDrop: stimmyDropFixture,
  narcorDust: narcorDustFixture,
  redNarcorHum: redNarcorHumFixture,
  // R3399000: Classic+'s signatures take their own fixtures (fx/cards/classicplus/), as the engine emits each card's events.
  pancakeFlip: pancakeFlipFixture,
  pancakeMouth: pancakeMouthFixture,
  batterBubble: batterBubbleFixture,
  doughArm: doughArmFixture,
  flourCloud: flourCloudFixture,
  waffleGrid: waffleGridFixture,
  whiteout: whiteoutFixture,
  hungryPot: hungryPotFixture,
  spatulaFlip: spatulaFlipFixture,
  pancakeTray: pancakeTrayFixture,
  lineup: lineupFixture,
  coinCall: coinCallFixture,
  sighMend: sighMendFixture,
  killNotch: killNotchFixture,
  zealotCyclone: zealotCycloneFixture,
  sepiaPortal: sepiaPortalFixture,
  drumBeat: drumBeatFixture,
  slateTest: slateTestFixture,
  giftBoxes: giftBoxesFixture,
  holoLoom: holoLoomFixture,
  bannerFold: bannerFoldFixture,
  puzzleBox: puzzleBoxFixture,
  dustRoulette: dustRouletteFixture,
  jackpotFlips: jackpotFlipsFixture,
  sealedEnvelope: sealedEnvelopeFixture,
  grapeBounce: grapeBounceFixture,
  vineRipen: vineRipenFixture,
  chaosLever: chaosLeverFixture,
  stairGlue: stairGlueFixture,
  packLob: packLobFixture,
  relicSpill: relicSpillFixture,
  printSlot: printSlotFixture,
  // R3395000: Stinkyscape 001 to 090's signatures (fx/cards/stinkyscape/signatureFixtures.ts).
  ...STINKYSCAPE_SIGNATURE_FIXTURES,
  // R4596000: the Infinite Assault's eight doctrine Mythics (fx/cards/infiniteassault/mythics.ts).
  ...ASSAULT_MYTHIC_FIXTURES,
};

/**
 * R3399000: Classic+'s two signatures whose gallery plays plan the most particles (their bursts' counts summed),
 * which fx-phone-frame.cy.tsx holds to the phone frame budget; classicplus/signatures.test.ts keeps the pick true.
 */
export const PHONE_HEAVIEST_SIGNATURES = ["classicplus-012-7", "classicplus-035"] as const;

/** R2794000: the lane of the viewer's unit row a gallery entrance lands in. */
export const GALLERY_ENTRANCE_LANE = 3;

/** R3338000: the Calls to Chaos the gallery's Big Crunch casts, two of its six (Core #95, Classic+ #73). */
const GALLERY_CRUNCH_CASTS = ["core-095", "classicplus-073"] as const;
/** R3338000: the lanes the gallery's 1v1 Final Destination Locks: every lane but its third. */
const GALLERY_LOCKED_LANES = [1, 2, 4, 5] as const;
/** R3338000: Dice of Doom's die, its jackpot face and the faces the gallery's miss and Embiggened rolls draw. */
const DOOM_SIDES = 100;
const DOOM_JACKPOT = 67;
const DOOM_MISS = 12;
const DOOM_LUCKY = 40;
/** R3338000: KY's Last Exam's right answer, its damage (its catalog `damage`). */
const GALLERY_EXAM_DAMAGE = 30;
/** R3338000: the health 1v1 Final Destination sets each hero's to. */
const GALLERY_FINAL_HEALTH = 1;

type FixtureOf = (view: PlayerView, instanceId: string, player: PlayerId, defId: string) => GameEvent[];

const cry = (instanceId: string, player: PlayerId, defId: string): GameEvent => ({ type: "hookResolving", sourceId: instanceId, defId, controller: player, hook: "cry" });
const fired = (instanceId: string, player: PlayerId, defId: string): GameEvent => ({ type: "trapFired", instanceId, defId, controller: player, row: "backrow", lane: GALLERY_TRAP_LANE });

/** R2800000: a board clear's set piece, on the wipe fixture under its hook's marker. */
const wipeFixture: FixtureOf = (view, instanceId, player, defId) => [cry(instanceId, player, defId), ...motifFixture("wipe", view, instanceId, player)];

/**
 * R3338000: how Dice of Doom's roll lands: a 67 (every Terminus card added), a miss, or an Embiggened
 * miss (Lucky rolls it twice, keeping its first face, and gains Lucky +1 for good).
 */
export type DoomRoll = "jackpot" | "miss" | "embiggened";

/** R3338000: Dice of Doom's run under its marker, as its own seat sees it (the cards it adds named, R202's other seat aside). */
export function doomFixture(_view: PlayerView, instanceId: string, player: PlayerId, roll: DoomRoll, defId: string = "stinkyscape-154"): GameEvent[] {
  const faces = roll === "jackpot" ? [DOOM_JACKPOT] : roll === "miss" ? [DOOM_MISS] : [DOOM_MISS, DOOM_LUCKY];
  const events: GameEvent[] = [
    cry(instanceId, player, defId),
    { type: "rolled", player, instanceId, defId, kind: "die", sides: DOOM_SIDES, rolls: [{ faces, kept: 0 }] },
  ];
  if (roll === "embiggened") events.push({ type: "keywordGranted", instanceId, keyword: { kind: "Lucky", n: 1 } });
  if (roll === "jackpot") {
    TERMINUS_IDS.forEach((terminus, k) => events.push({ type: "addedToHand", player, instanceId: `fx-terminus-${String(k)}`, defId: terminus }));
  }
  return events;
}

/**
 * R2800000, R3338000: each set piece's fixture under the gallery's play of `instanceId`: a board clear's
 * the wipe fixture (Farewell's exiles every unit and the cards in both graveyards), and each Terminus
 * card's its own run: Olivian Expanse adds the Terminus card it Discovers, KY's Last Exam deals its
 * damage to the enemy hero, Event Horizon owes its extra turn, Last Word fires and ends the enemy's turn
 * with its units' Charge owed, 1v1 Final Destination fires and Locks every lane but its third, sets both
 * heroes to 1 and discards a Spell from the enemy's hand, The Big Crunch casts two Calls to Chaos, and
 * Dice of Doom rolls its 67.
 */
export const SET_PIECE_FIXTURES: { readonly [K in SetPieceKey]: FixtureOf } = {
  nether: wipeFixture,
  voidFold: wipeFixture,
  vortex: wipeFixture,
  farewell: (view, instanceId, player, defId) => {
    const units = [...view.you.units, ...view.opponent.units].flatMap((unit) => (unit === null ? [] : [unit]));
    const piles = [view.you, view.opponent].flatMap((side) => side.graveyard.map((card): GameEvent => ({ type: "exiled", instanceId: card.instanceId, defId: card.defId, owner: side.player })));
    return [
      cry(instanceId, player, defId),
      ...units.map((unit): GameEvent => ({ type: "exiled", instanceId: unit.instanceId, defId: unit.defId, owner: unit.owner })),
      ...piles,
    ];
  },
  terminusRift: (_view, instanceId, player, defId) => [
    cry(instanceId, player, defId),
    { type: "addedToHand", player, instanceId: "fx-terminus-picked", defId: TERMINUS_IDS[3] ?? defId },
  ],
  lastExam: (_view, instanceId, player, defId) => [
    cry(instanceId, player, defId),
    { type: "damage", sourceId: instanceId, targetId: `hero-${opponentOf(player)}`, amount: GALLERY_EXAM_DAMAGE, combat: false },
  ],
  eventHorizon: (_view, instanceId, player, defId) => [cry(instanceId, player, defId), { type: "modifierChanged", player, modifierId: "extraTurns", added: true }],
  lastWord: (_view, instanceId, player, defId) => [
    fired(instanceId, player, defId),
    { type: "enteredGraveyard", instanceId, defId, owner: player },
    { type: "modifierChanged", player: opponentOf(player), modifierId: "fx-turn-ends", added: true },
    { type: "modifierChanged", player, modifierId: "fx-charge", added: true },
  ],
  finalDestination: (view, instanceId, player, defId) => {
    const hand = Array.isArray(view.opponent.hand) ? view.opponent.hand : [];
    const spell = hand[0];
    return [
      fired(instanceId, player, defId),
      ...GALLERY_LOCKED_LANES.flatMap((lane) =>
        [opponentOf(player), player].flatMap((who) => (["units", "backrow"] as const).map((row): GameEvent => ({ type: "locked", player: who, row, lane }))),
      ),
      ...[player, opponentOf(player)].map((who): GameEvent => ({ type: "healthSet", player: who, health: GALLERY_FINAL_HEALTH, sourceId: instanceId })),
      ...(spell === undefined
        ? [{ type: "discarded", instanceId: "fx-discarded-1", defId: "core-016", owner: opponentOf(player) } satisfies GameEvent]
        : [{ type: "discarded", instanceId: spell.instanceId, defId: spell.defId, owner: opponentOf(player) } satisfies GameEvent]),
      { type: "enteredGraveyard", instanceId, defId, owner: player },
    ];
  },
  bigCrunch: (_view, instanceId, player, defId) => [
    cry(instanceId, player, defId),
    ...GALLERY_CRUNCH_CASTS.flatMap((cast, k): GameEvent[] => {
      const id = `fx-crunch-${String(k)}`;
      return [
        { type: "cardPlayed", player, instanceId: id, defId: cast, costPaid: 0 },
        { type: "cardResolved", player, instanceId: id, defId: cast, permanent: false, costPaid: 0 },
      ];
    }),
  ],
  diceOfDoom: (view, instanceId, player, defId) => doomFixture(view, instanceId, player, "jackpot", defId),
};

/** R3332000: the backrow lane a Field Spell's gallery entrance lands in, the first, where its aura stands (`galleryFieldView`). */
const GALLERY_FIELD_ENTRANCE_LANE = 1;

/** R3332001: the board an entrance reads, for one that reads it (Felinor Fiender's Felinors; R3334004 Starfleet Commander's Dormant Starship). */
const ENTRANCE_BOARDS: Partial<Record<EntranceKey, (view: PlayerView) => PlayerView>> = {
  felinorAssembly: felinorBoard,
  fleetCommand: fleetBoard,
  // R3399000: Felinor Flagbearer's ribbons and Prime's banner shadow reach the Felinors beside them.
  bannerPlant: felinorBoard,
  greatBanner: felinorBoard,
};

/** R3389001: Back from the GY's board: its caster's first unit zone open, so the Unit it raises lands alone there, no Stack. */
function openFirstZone(view: PlayerView): PlayerView {
  return { ...view, you: { ...view.you, units: view.you.units.map((unit, k) => (k === 0 ? null : unit)) } };
}

/** R3389001: the board a recipe reads, for one that reads it. R3395000: and one whose fixture summons, its zones open. */
const RECIPE_BOARDS: Partial<Record<CardRecipeKey, (view: PlayerView) => PlayerView>> = { graveRise: openFirstZone, ...STINKYSCAPE_SIGNATURE_BOARDS };

/**
 * R3332001: the board the gallery plays `defId` over: its entrance's own (`ENTRANCE_BOARDS`), R3389001
 * else its recipe's (`RECIPE_BOARDS`), else `view` itself.
 */
export function galleryBoardOf(defId: string, view: PlayerView, table: ReadonlyMap<string, FxCardEntry> = FX_CARD_TABLE): PlayerView {
  const key = entranceKeyOf(defId, table);
  const entry = table.get(defId);
  const board = (key === undefined ? undefined : ENTRANCE_BOARDS[key]) ?? (entry?.kind === "bespoke" ? RECIPE_BOARDS[entry.key] : undefined);
  return board === undefined ? view : board(view);
}

/**
 * #2793: a card's table entry played out: the viewer plays the n-th play's id, its play's fixture
 * resolves under it (a set piece's, and R2797000 a hook's, on its hook's marker, and a Trap's after its
 * own `trapFired`), and it resolves. An `entrance` and an `aura` play nothing under it: the card landing
 * draws the one, the card standing on the board the other. R2794000: a marquee Unit lands first, so its
 * entrance plays, then its play's fixture (Nature Titan's Cry); a set piece's play stays the board clear
 * alone. R3332000: a Field Spell with an entrance lands face up in the backrow's first zone.
 */
export function galleryCardEvents(defId: string, play: GalleryCardPlay, view: PlayerView, n = 0): GameEvent[] {
  const instanceId = galleryPlayId(n);
  const player = view.viewer;
  // R3332000: a Field Spell lands face up in the backrow, where its aura stands.
  const field = CATALOG[defId]?.type === "Field Spell";
  const zone = field ? ({ row: "backrow", lane: GALLERY_FIELD_ENTRANCE_LANE } as const) : ({ row: "units", lane: GALLERY_ENTRANCE_LANE } as const);
  const landing: GameEvent[] = play.kind !== "setPiece" && entranceKeyOf(defId) !== undefined ? [{ type: "summoned", player, instanceId, defId, ...zone }] : [];
  const under = ((): GameEvent[] => {
    switch (play.kind) {
      case "board": {
        // R2797000: a Trap's `cast` plays from its own firing, which snap's fixture is in its place.
        if (!isTrapType(CATALOG[defId]?.type)) return motifFixture(play.motif, view, instanceId, player);
        const fired: GameEvent = { type: "trapFired", instanceId, defId, controller: player, row: "backrow", lane: GALLERY_TRAP_LANE };
        return play.motif === "snap" ? [fired] : [fired, ...motifFixture(play.motif, view, instanceId, player)];
      }
      case "recipe":
        return RECIPE_FIXTURES[play.key](view, instanceId, player, defId);
      case "setPiece":
        return SET_PIECE_FIXTURES[play.key](view, instanceId, player, defId);
      case "hook":
        return [
          { type: "hookResolving", sourceId: instanceId, defId, controller: player, hook: GALLERY_HOOK_KINDS[play.hook] },
          ...motifFixture(play.motif, view, instanceId, player),
        ];
      case "entrance":
      case "aura":
        return [];
    }
  })();
  return [
    { type: "cardPlayed", player, instanceId, defId, costPaid: 1 },
    ...landing,
    ...under,
    { type: "cardResolved", player, instanceId, defId, permanent: false, costPaid: 1 },
  ];
}

/**
 * R3399000: `view` with the gallery's play `n` of `defId` in the viewer's hand, as a real play starts: its
 * cast, a Legendary's rays and a Mythic Spell's takeover rise from the card in hand (`cardPlayed`'s target),
 * which the board still shows while it plans the play. The card is the viewer's own, so its face is theirs.
 */
export function galleryHandOf(defId: string, view: PlayerView, n: number): PlayerView {
  const hand = Array.isArray(view.you.hand) ? view.you.hand : [];
  const printed = CATALOG[defId]?.cost ?? 0;
  const cost = typeof printed === "number" ? printed : printed === "X" ? 0 : printed.base;
  return { ...view, you: { ...view.you, hand: [...hand, { instanceId: galleryPlayId(n), defId, radiant: false, cost }] } };
}

/**
 * #2793: the view a card plays over: a Field Spell's or a Field Trap's own, face up in the viewer's
 * first backrow zone, so its aura stands there (fx/aura/plan.ts); R3400000 a Unit whose entry wears a
 * `tile` aura, standing in the lane its entrance lands in (`GALLERY_ENTRANCE_LANE`) under its own id, so
 * its aura stands on its tile; any other card's the view as it is.
 */
export function galleryFieldView(defId: string, view: PlayerView, table: ReadonlyMap<string, FxCardEntry> = FX_CARD_TABLE): PlayerView {
  const type = CATALOG[defId]?.type;
  const entry = table.get(defId);
  const aura = entry?.kind === "hooks" || entry?.kind === "bespoke" ? entry.aura : undefined;
  if (type === "Unit" && aura?.scope === "tile") {
    const units = view.you.units.map((unit, k) => (unit === null || k !== GALLERY_ENTRANCE_LANE - 1 ? unit : { ...unit, defId }));
    return { ...view, you: { ...view.you, units } };
  }
  const first = view.you.backrow[0];
  if (type === undefined || !isAuraFieldType(type) || first === null || first === undefined || first.faceDown) return view;
  return { ...view, you: { ...view.you, backrow: [{ ...first, defId, type }, ...view.you.backrow.slice(1)] } };
}
