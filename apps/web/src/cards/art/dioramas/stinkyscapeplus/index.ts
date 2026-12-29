// R3350000: Stinkyscape+'s dioramas, one file a card.

import type { Diorama } from "../types.ts";
// The scene cards' (scene.ts, R3331000; stinkyscapePlusRecipes.ts):
import { DIORAMA as FORESHADOW } from "./foreshadow.ts";
import { DIORAMA as BLACK_HOLE } from "./blackHole.ts";
import { DIORAMA as SLASHED_DREAM_CRIES_IN_RED } from "./slashedDreamCriesInRed.ts";
import { DIORAMA as A_GLIMPSE_INTO_THE_ENDLESS_SEA } from "./aGlimpseIntoTheEndlessSea.ts";
import { DIORAMA as THE_LAST_VOYAGE } from "./theLastVoyage.ts";
import { DIORAMA as DOOMSAYER } from "./doomsayer.ts";
import { DIORAMA as ENDLESS_EXPEDITION } from "./endlessExpedition.ts";
import { DIORAMA as ANIMOSITY } from "./animosity.ts";
import { DIORAMA as TOXOPID } from "./toxopid.ts";
import { DIORAMA as GREAT_PAPERCLIP_THEORY_II } from "./greatPaperclipTheoryII.ts";
import { DIORAMA as GREAT_PAPERCLIP_THEORY_III } from "./greatPaperclipTheoryIII.ts";
import { DIORAMA as THE_FAR_VAGABOND } from "./theFarVagabond.ts";
import { DIORAMA as HORIZON_BREAKER } from "./horizonBreaker.ts";
// The painter's own under the Mindustrial overlay (stinkyscapeplus.ts `stinkyscapePlusSvg`):
import { DIORAMA as TOXOPID_LEG } from "./toxopidLeg.ts";
import { DIORAMA as TEARS_OF_THE_KWZKI_TREE } from "./tearsOfTheKwzkiTree.ts";
import { DIORAMA as SUPERNOVA } from "./supernova.ts";
import { DIORAMA as ALNILAM } from "./alnilam.ts";
import { DIORAMA as THE_ENIGMATA } from "./theEnigmata.ts";
// The Terminus Starships (stinkyscapeplus.ts `terminusShipParts`):
import { DIORAMA as TERMINUS_ARK_OF_ASHES } from "./terminusArkOfAshes.ts";
import { DIORAMA as TERMINUS_DYING_EMBER } from "./terminusDyingEmber.ts";
import { DIORAMA as TERMINUS_HEAT_DEATH_PILGRIM } from "./terminusHeatDeathPilgrim.ts";
import { DIORAMA as TERMINUS_ENTROPYS_WAKE } from "./terminusEntropysWake.ts";
import { DIORAMA as TERMINUS_RED_GIANT_REQUIEM } from "./terminusRedGiantRequiem.ts";
import { DIORAMA as TERMINUS_COLD_EXODUS } from "./terminusColdExodus.ts";
import { DIORAMA as TERMINUS_OMEGA_DRIFT } from "./terminusOmegaDrift.ts";
import { DIORAMA as TERMINUS_FARTHEST_SHORE } from "./terminusFarthestShore.ts";
import { DIORAMA as TERMINUS_NIGHTFALL_COVENANT } from "./terminusNightfallCovenant.ts";
import { DIORAMA as TERMINUS_VACUUM_PSALM } from "./terminusVacuumPsalm.ts";
import { DIORAMA as TERMINUS_LAST_LIGHT } from "./terminusLastLight.ts";
import { DIORAMA as TERMINUS_ASHEN_SKIFF } from "./terminusAshenSkiff.ts";
import { DIORAMA as TERMINUS_FINAL_FERRY } from "./terminusFinalFerry.ts";
import { DIORAMA as TERMINUS_DUSK_TENDER } from "./terminusDuskTender.ts";
import { DIORAMA as TERMINUS_CINDER_BARGE } from "./terminusCinderBarge.ts";
import { DIORAMA as TERMINUS_GRAVE_HORIZON } from "./terminusGraveHorizon.ts";
import { DIORAMA as TERMINUS_LONG_GOODBYE } from "./terminusLongGoodbye.ts";
import { DIORAMA as TERMINUS_COLD_SUN } from "./terminusColdSun.ts";
import { DIORAMA as TERMINUS_FINAL_HARVEST } from "./terminusFinalHarvest.ts";
import { DIORAMA as TERMINUS_STARLESS_HYMN } from "./terminusStarlessHymn.ts";

export const STINKYSCAPEPLUS_DIORAMAS: readonly Diorama[] = [
  // The scene cards':
  FORESHADOW,
  BLACK_HOLE,
  SLASHED_DREAM_CRIES_IN_RED,
  A_GLIMPSE_INTO_THE_ENDLESS_SEA,
  THE_LAST_VOYAGE,
  DOOMSAYER,
  ENDLESS_EXPEDITION,
  ANIMOSITY,
  TOXOPID,
  GREAT_PAPERCLIP_THEORY_II,
  GREAT_PAPERCLIP_THEORY_III,
  THE_FAR_VAGABOND,
  HORIZON_BREAKER,
  // The painter's own:
  TOXOPID_LEG,
  TEARS_OF_THE_KWZKI_TREE,
  SUPERNOVA,
  ALNILAM,
  THE_ENIGMATA,
  // The Terminus Starships':
  TERMINUS_ARK_OF_ASHES,
  TERMINUS_DYING_EMBER,
  TERMINUS_HEAT_DEATH_PILGRIM,
  TERMINUS_ENTROPYS_WAKE,
  TERMINUS_RED_GIANT_REQUIEM,
  TERMINUS_COLD_EXODUS,
  TERMINUS_OMEGA_DRIFT,
  TERMINUS_FARTHEST_SHORE,
  TERMINUS_NIGHTFALL_COVENANT,
  TERMINUS_VACUUM_PSALM,
  TERMINUS_LAST_LIGHT,
  TERMINUS_ASHEN_SKIFF,
  TERMINUS_FINAL_FERRY,
  TERMINUS_DUSK_TENDER,
  TERMINUS_CINDER_BARGE,
  TERMINUS_GRAVE_HORIZON,
  TERMINUS_LONG_GOODBYE,
  TERMINUS_COLD_SUN,
  TERMINUS_FINAL_HARVEST,
  TERMINUS_STARLESS_HYMN,
];
