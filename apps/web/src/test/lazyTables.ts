// The tables the client loads after its first screen, installed for tests (#5437). The component specs' support
// (`e2e/support/component.tsx`) calls `installLazyTablesForTests`; vitest installs each table when its reader is
// imported (`lazyTablePlugin.ts`, #9033). A new table gets an entry in `lazyTableList.ts`, an installer in
// `tables/` and a line here. Browser-safe: no `node:` and no `vitest` import, as the component support bundles this file.

import { setSfxForTests } from "../audio/sfxLoader.ts";
import { installSceneData } from "../cards/art/scene.ts";
import { loadCardTables } from "../cards/chinese.ts";
import { installCosmeticOffers } from "../cards/versions.ts";
import { install as installChinese } from "./tables/chinese.ts";
import { install as installOffers } from "./tables/offers.ts";
import { install as installScene } from "./tables/scene.ts";
import { install as installSfx } from "./tables/sfx.ts";

/** Synchronous but for the Chinese tables, the one download, so its `await` comes last. */
export async function installLazyTablesForTests(): Promise<void> {
  installScene(installSceneData);
  installOffers(installCosmeticOffers);
  installSfx(setSfxForTests);
  await installChinese(loadCardTables);
}
