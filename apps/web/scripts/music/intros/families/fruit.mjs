import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "fruit",
  palette: { lead: GM.marimba, second: GM.kalimba, bass: GM.acBass, color: GM.steel, style: "bounce", modes: ["major", "mixolydian"], feel: "fast", center: 69 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "bounce", meters: [4, 3], forces: "marimba and steel drums" },
  build: orchestralIntro,
};
