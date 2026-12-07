import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "terminus",
  palette: { lead: GM.organ, second: GM.choirPad, bass: GM.contrabass, color: GM.bells, style: "swell", modes: ["minor", "phrygian"], feel: "slow", center: 62 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "swell", meters: [4, 3], forces: "organ and choir" },
  build: orchestralIntro,
};
