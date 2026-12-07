import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "jlockeed",
  palette: { lead: GM.synthBrass, second: GM.strings, bass: GM.contrabass, color: GM.bells, style: "march", modes: ["minor", "dorian"], feel: "mid", center: 65 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "march", meters: [4], forces: "synth brass and strings" },
  build: orchestralIntro,
};
