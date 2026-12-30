// R502: #21 Hinder and #27 Blood Ridden Glowy Jelly Bean show why `cardPlayed` after its own
// `drawn` identifies Cast on draw (SPEC §2.4, R58). The predicate lives in `game/castOnDraw.ts`
// so the animation queue can read it without importing the effects layer; this module keeps its
// name for the layer's importers.

export { castOnDrawAt } from "../game/castOnDraw.ts";
