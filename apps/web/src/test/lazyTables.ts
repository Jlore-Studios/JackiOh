// The tables the client loads after its first screen, installed for tests. Two setups install them before
// any test or spec module loads: `test/setup.ts` for vitest and `e2e/support/component.tsx` for the
// component specs, which the daily super run alone runs (#5437). A table the client starts loading lazily
// is added here once, and both setups get it.
//
// Browser-safe: no `node:` and no `vitest` import, as the component support bundles this file.

import { setSfxForTests } from "../audio/sfxLoader.ts";
import * as sfxRecipes from "../audio/sfx.ts";
import { installSceneData } from "../cards/art/scene.ts";
import { ALT_SCENE_RECIPES, drawFigure, SCENE_KIT, SCENE_RECIPES } from "../cards/art/sceneData.ts";
import { loadCardTables } from "../cards/chinese.ts";
import { installCosmeticOffers } from "../cards/versions.ts";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";

/**
 * Fill every lazily loaded table the way the client's loaders do, so a test or a spec reads each as
 * already there. The scene tables, the offers and the sound-effect recipes install synchronously, the
 * moment this is called; the Chinese tables are the one download, so its `await` comes last and the
 * promise settles once they are in.
 */
export async function installLazyTablesForTests(): Promise<void> {
  // #4222: the scene tables load beside the engine module in the client, but every art test reads them
  // as already installed, the way the module is: the setup installs them before any test file imports.
  installSceneData({ SCENE_KIT, drawFigure, SCENE_RECIPES, ALT_SCENE_RECIPES });

  // #4714: the cosmetic offers load beside the scene tables in the client, but every test reads them as already
  // installed, the way the scene tables are.
  installCosmeticOffers(COSMETIC_OFFERS);

  // #4428: the sound-effect recipes load lazily in the client, but every test reads them as already
  // there, the way the scene tables are. A test that needs them missing (an early sound's skip) empties
  // them itself with `deferSfxForTests()`.
  setSfxForTests(sfxRecipes);

  // #4180: the Chinese card tables load on demand in the client, but every test reads them as already
  // there, the way the engine module is: the setup awaits them before any test file is imported.
  await loadCardTables();
}
