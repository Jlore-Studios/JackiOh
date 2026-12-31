// R3350000 (#3350): every Mythic's diorama, one file a card in its set's directory. Per-card art data that grows with each
// Mythic, so it loads with the scene tables (#3499): only `sceneData.ts` imports it, and `net/first-load.test.ts` fails on
// a module the entry loads that would. `index.ts` reads it through scene.ts's slot.

import { CLASSIC_DIORAMAS } from "./classic/index.ts";
import { CLASSICPLUS_DIORAMAS } from "./classicplus/index.ts";
import { CORE_DIORAMAS } from "./core/index.ts";
import { FELINORS_VS_HUMANS_DIORAMAS } from "./felinorsvshumans/index.ts";
import { INFINITE_ASSAULT_DIORAMAS } from "./infiniteassault/index.ts";
import { MEDITATIVE_DIORAMAS } from "./meditative/index.ts";
import { MEDITATIVEPLUS_DIORAMAS } from "./meditativeplus/index.ts";
import { JLORE_JLARDS_DIORAMAS } from "./jlorejlards/index.ts";
import { PUZZLE_BOX_DIORAMAS } from "./puzzlebox/index.ts";
import { STINKYSCAPE_DIORAMAS } from "./stinkyscape/index.ts";
import { STINKYSCAPEPLUS_DIORAMAS } from "./stinkyscapeplus/index.ts";
import { STINKYSCAPE_PLUS_PLUS_DIORAMAS } from "./stinkyscapeplusplus/index.ts";
import { TRAININGGROUNDS_DIORAMAS } from "./traininggrounds/index.ts";
import { VAINGLORIOUS_DIORAMAS } from "./vainglorious/index.ts";
import { VAINGLORIOUS_PLUS_DIORAMAS } from "./vaingloriousplus/index.ts";
import type { Diorama } from "./types.ts";

/** R3350000: every diorama, by its card's id. */
export const DIORAMAS: ReadonlyMap<string, Diorama> = new Map(
  [
    ...CORE_DIORAMAS,
    ...CLASSIC_DIORAMAS,
    ...CLASSICPLUS_DIORAMAS,
    ...MEDITATIVE_DIORAMAS,
    ...MEDITATIVEPLUS_DIORAMAS,
    ...STINKYSCAPE_DIORAMAS,
    ...TRAININGGROUNDS_DIORAMAS,
    ...STINKYSCAPEPLUS_DIORAMAS,
    ...INFINITE_ASSAULT_DIORAMAS,
    ...FELINORS_VS_HUMANS_DIORAMAS,
    ...STINKYSCAPE_PLUS_PLUS_DIORAMAS,
    ...VAINGLORIOUS_DIORAMAS,
    ...PUZZLE_BOX_DIORAMAS,
    ...JLORE_JLARDS_DIORAMAS,
    ...VAINGLORIOUS_PLUS_DIORAMAS,
  ].map((diorama) => [diorama.id, diorama]),
);
