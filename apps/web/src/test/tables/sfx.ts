// #4428: a test that needs the recipes missing (an early sound's skip) empties them itself with `deferSfxForTests()`.

import * as sfxRecipes from "../../audio/sfx.ts";
import type { setSfxForTests } from "../../audio/sfxLoader.ts";

export function install(setSfx: typeof setSfxForTests): void {
  setSfx(sfxRecipes);
}
