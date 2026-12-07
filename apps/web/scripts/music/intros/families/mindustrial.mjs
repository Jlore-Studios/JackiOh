import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "mindustrial",
  palette: { lead: GM.square, second: GM.metalPad, bass: GM.synthBass1, color: GM.glock, style: "synth", modes: ["dorian", "minor"], feel: "fast", center: 64 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "synth", meters: [4], forces: "electronic" },
  build: orchestralIntro,
};
