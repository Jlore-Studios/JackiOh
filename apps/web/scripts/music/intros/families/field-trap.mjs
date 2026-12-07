import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "field-trap",
  palette: { lead: GM.englishHorn, second: GM.organ, bass: GM.contrabass, color: GM.celesta, style: "dark", modes: ["phrygian", "harmonic"], feel: "slow", center: 64 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "dark", meters: [4, 3], forces: "orchestral" },
  build: orchestralIntro,
};
