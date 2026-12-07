import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "edm",
  palette: { lead: GM.saw, second: GM.warmPad, bass: GM.synthBass2, color: GM.square, style: "synth", modes: ["minor"], feel: "fast", center: 67 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "synth", meters: [4], forces: "electronic" },
  build: orchestralIntro,
};
