import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "book",
  palette: { lead: GM.harpsichord, second: GM.pizz, bass: GM.bassoon, color: GM.celesta, style: "baroque", modes: ["harmonic", "dorian", "major"], feel: "mid", center: 69 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "baroque", meters: [4, 3], forces: "baroque chamber" },
  build: orchestralIntro,
};
