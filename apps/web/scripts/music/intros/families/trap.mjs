import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "trap",
  palette: { lead: GM.oboe, second: GM.tremolo, bass: GM.contrabass, color: GM.celesta, style: "dark", modes: ["harmonic", "phrygian", "minor"], feel: "slow", center: 67 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "dark", meters: [4], forces: "orchestral" },
  build: orchestralIntro,
};
