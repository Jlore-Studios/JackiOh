import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "acclaimed",
  palette: { lead: GM.trumpet, second: GM.brass, bass: GM.contrabass, color: GM.orchHit, style: "boom", modes: ["minor", "harmonic"], feel: "mid", center: 67 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "boom", meters: [4], forces: "orchestral" },
  build: orchestralIntro,
};
