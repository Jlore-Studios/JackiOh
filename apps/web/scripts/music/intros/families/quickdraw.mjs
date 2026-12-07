import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "quickdraw",
  palette: { lead: GM.whistle, second: GM.steel, bass: GM.acBass, color: GM.banjo, style: "gallop", modes: ["mixolydian", "dorian"], feel: "fast", center: 76 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "gallop", meters: [4, 3], forces: "western folk" },
  build: orchestralIntro,
};
