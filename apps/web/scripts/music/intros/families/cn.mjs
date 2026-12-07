import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "cn",
  palette: { lead: GM.dulcimer, second: GM.strings, bass: GM.acBass, color: GM.kalimba, style: "sparkle", modes: ["major", "dorian"], feel: "mid", center: 72 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "sparkle", meters: [4, 3], forces: "dulcimer and kalimba" },
  build: orchestralIntro,
};
