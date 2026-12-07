import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "felinor",
  palette: { lead: GM.pizz, second: GM.strings, bass: GM.pizz, color: GM.glock, style: "pizz", modes: ["dorian", "major", "harmonic"], feel: "fast", center: 69, alts: { color: [GM.glock, GM.clarinet] } },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "pizz", meters: [4, 3], forces: "pizzicato strings" },
  build: orchestralIntro,
};
