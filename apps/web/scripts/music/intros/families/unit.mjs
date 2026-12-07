import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "unit",
  palette: { lead: GM.trumpet, second: GM.horn, bass: GM.contrabass, color: GM.harp, style: "fanfare", modes: ["major", "dorian", "minor"], feel: "mid", center: 68, alts: { lead: [GM.trumpet, GM.horn], second: [GM.horn, GM.strings] } },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "fanfare", meters: [4], forces: "orchestral" },
  build: orchestralIntro,
};
