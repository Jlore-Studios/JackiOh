import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "tavern",
  palette: { lead: GM.fiddle, second: GM.nylon, bass: GM.acBass, color: GM.harp, style: "bounce", modes: ["major", "mixolydian"], feel: "fast", center: 72 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "bounce", meters: [4, 3], forces: "folk" },
  build: orchestralIntro,
};
