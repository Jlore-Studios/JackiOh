import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "pancake",
  palette: {
    lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.glock, style: "brass", modes: ["major", "lydian", "mixolydian"], feel: "mid", center: 70,
    alts: { second: [GM.brass, GM.horn, GM.trombone], color: [GM.glock, GM.xylophone, GM.bells] },
  },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "brass", meters: [4], forces: "brass band" },
  build: orchestralIntro,
};
