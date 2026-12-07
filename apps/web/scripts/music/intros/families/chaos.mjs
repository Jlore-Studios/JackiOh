import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "chaos",
  palette: { lead: GM.calliope, second: GM.xylophone, bass: GM.tuba, color: GM.glock, style: "carnival", modes: ["harmonic", "mixolydian"], feel: "fast", center: 74 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "carnival", meters: [4, 3], forces: "fairground" },
  build: orchestralIntro,
};
