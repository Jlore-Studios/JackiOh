import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "weapon",
  palette: { lead: GM.synthBrass, second: GM.brass, bass: GM.contrabass, color: GM.orchHit, style: "boom", modes: ["minor", "harmonic"], feel: "mid", center: 62 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "boom", meters: [4], forces: "synth brass and orchestra hits" },
  build: orchestralIntro,
};
