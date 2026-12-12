// The tables the client loads after its first screen, installed for tests by both setups, `test/setup.ts` for
// vitest and `e2e/support/component.tsx` for the component specs (#5437): a table added here reaches both.
// Browser-safe: no `node:` and no `vitest` import, as the component support bundles this file.

import { setSfxForTests } from "../audio/sfxLoader.ts";
import * as sfxRecipes from "../audio/sfx.ts";
import { installSceneData } from "../cards/art/scene.ts";
import { ALT_SCENE_RECIPES, drawFigure, SCENE_KIT, SCENE_RECIPES } from "../cards/art/sceneData.ts";
import { loadCardTables } from "../cards/chinese.ts";
import { installCosmeticOffers } from "../cards/versions.ts";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";

/** Synchronous but for the Chinese tables, the one download, so its `await` comes last. */
export async function installLazyTablesForTests(): Promise<void> {
  // #4222: the client loads these beside the engine module; every art test reads them as installed.
  installSceneData({ SCENE_KIT, drawFigure, SCENE_RECIPES, ALT_SCENE_RECIPES });

  // #4714
  installCosmeticOffers(COSMETIC_OFFERS);

  // #4428: a test that needs them missing (an early sound's skip) empties them itself with `deferSfxForTests()`.
  setSfxForTests(sfxRecipes);

  // #4180: loaded on demand in the client.
  await loadCardTables();
}
