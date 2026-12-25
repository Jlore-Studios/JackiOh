// #4222: the client loads these beside the engine module; every art test reads them as installed.

import type { installSceneData } from "../../cards/art/scene.ts";
import { SCENE_TABLES } from "../../cards/art/sceneData.ts";

export function install(installScene: typeof installSceneData): void {
  installScene(SCENE_TABLES);
}
