import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "ai",
  palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "synth", modes: ["minor", "dorian"], feel: "fast", center: 67 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "synth", meters: [4], forces: "electronic" },
  build: orchestralIntro,
};
