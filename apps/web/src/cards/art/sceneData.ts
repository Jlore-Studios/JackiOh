// #4222: the scene data as one lazily-imported module. `sceneLoader.ts` is the only module that
// imports this one, dynamically, so the kits, both recipe tables, the painters (#9112) and the dioramas (#3499)
// leave the first load and arrive in a chunk beside the engine module. Nothing else in the client names the kits or the
// recipes, and nothing the entry loads names a painter or the dioramas' table: `first-load.test.ts` fails a static
// import that would.

import { DIORAMAS } from "./dioramas/table.ts";
import { drawFigure } from "./figureKit.ts";
import type { SceneTables } from "./scene.ts";
import { SCENE_KIT } from "./sceneKit.ts";
import { ALT_SCENE_RECIPES, SCENE_RECIPES } from "./sceneRecipes.ts";
import { STARSHIP_DESIGNS } from "./starshipHulls.ts";
import { anomalySvg, shipyardIdleOf, starshipModuleIconSvg, starshipModuleSvg, starshipSvg, stinkyParts, stinkyscapeSvg } from "./stinkyscape.ts";
import { mindustrialOverlay, paintsUnderOverlay, stinkyscapePlusSvg, terminusShipParts } from "./stinkyscapeplus.ts";
import { legacySvg, trainingGroundsSvg } from "./traininggrounds.ts";

export { ALT_SCENE_RECIPES, drawFigure, SCENE_KIT, SCENE_RECIPES };

/** Everything `installSceneData` fills its slot with: each installer passes it whole. */
export const SCENE_TABLES: SceneTables = {
  SCENE_KIT,
  drawFigure,
  SCENE_RECIPES,
  ALT_SCENE_RECIPES,
  stinkyscapeSvg,
  stinkyParts,
  starshipSvg,
  starshipModuleIconSvg,
  starshipModuleSvg,
  anomalySvg,
  shipyardIdleOf,
  stinkyscapePlusSvg,
  mindustrialOverlay,
  paintsUnderOverlay,
  terminusShipParts,
  trainingGroundsSvg,
  legacySvg,
  STARSHIP_DESIGNS,
  DIORAMAS,
};
