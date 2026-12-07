import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "field-spell",
  palette: { lead: GM.flute, second: GM.choir, bass: GM.cello, color: GM.harp, style: "swell", modes: ["major", "lydian", "mixolydian"], feel: "slow", center: 74, alts: { lead: [GM.flute, GM.oboe, GM.clarinet] } },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "swell", meters: [4, 3], forces: "orchestral" },
  build: orchestralIntro,
};
